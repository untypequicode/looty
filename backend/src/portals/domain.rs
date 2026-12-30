//! Nom de domaine d'un portail (ADR 0028). Un administrateur de l'instance l'attribue ; sur ce domaine, seul le
//! portail répond. `guard` est la première chose que rencontre une requête : il reconnaît le domaine, retire la session
//! et refuse tout ce qui n'est pas ce portail. Le code secret du portail n'est pas donné à qui vient par le domaine :
//! ses adresses y sont `/api/portals/domain/…`.

use axum::{
    extract::{Path, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode, Uri},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{delete, get, put},
    Extension, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::access::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Ce qui remplace le code dans les adresses d'un domaine (un vrai code a 24 caractères).
const ALIAS: &str = "domain";

pub(super) fn admin_routes() -> Router<AppState> {
    Router::new().route("/domains", get(list)).route("/domains/{domain}", delete(forget)).route("/{id}/domain", put(assign))
}

/// La requête est arrivée par le domaine d'un portail. `code` : absent si ce domaine n'a plus de portail.
#[derive(Clone, Debug)]
pub struct AtDomain {
    code: Option<String>,
}

/// Le portail demandé : son vrai code, et l'adresse de ses routes telle que le visiteur la voit.
#[derive(Clone, Debug)]
pub(super) struct Door {
    pub code: String,
    pub at_domain: bool,
}

impl Door {
    pub fn new(at: Option<Extension<AtDomain>>, given: &str) -> Door {
        match at {
            None => Door { code: given.to_string(), at_domain: false },
            // Un domaine n'ouvre que son portail, jamais un autre dont on connaîtrait le code.
            Some(Extension(d)) => Door { code: d.code.filter(|_| given == ALIAS).unwrap_or_default(), at_domain: true },
        }
    }

    /// Début des routes de ce portail.
    pub fn base(&self) -> String {
        format!("/api/portals/{}", if self.at_domain { ALIAS } else { &self.code })
    }
}

/// Nom d'hôte sans port, en minuscules ; rien pour une adresse IP ou un nom sans point (réseau interne) : ni l'un ni
/// l'autre ne peut être le domaine d'un portail.
fn host_name(raw: &str) -> Option<String> {
    let host = raw.trim().split(':').next()?.trim_end_matches('.').to_ascii_lowercase();
    (host.contains('.') && host.parse::<std::net::Ipv4Addr>().is_err() && !host.starts_with('[')).then_some(host)
}

/// Noms par lesquels cette requête dit être arrivée : l'hôte, et celui que transmet le proxy inverse. Il suffit que l'un
/// d'eux soit celui d'un portail pour que le reste soit fermé : en ajouter un ne peut donc rien ouvrir.
fn asked_hosts(uri: &Uri, headers: &HeaderMap) -> Vec<String> {
    let mut out: Vec<String> = uri.host().and_then(host_name).into_iter().collect();
    for name in [header::HOST.as_str(), "x-forwarded-host"] {
        for v in headers.get_all(name).iter().filter_map(|v| v.to_str().ok()) {
            out.extend(v.split(',').filter_map(host_name));
        }
    }
    out.sort();
    out.dedup();
    out
}

fn url_host(url: &str) -> Option<String> {
    reqwest::Url::parse(url).ok()?.host_str().and_then(host_name)
}

/// Adresses de l'instance elle-même : jamais celles d'un portail, même si `BASE_URL` a changé depuis l'attribution.
fn own_hosts(state: &AppState) -> Vec<String> {
    [&state.base_url, &state.integrations_url].into_iter().filter_map(|u| url_host(u)).collect()
}

pub async fn guard(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    let own = own_hosts(&state);
    let hosts: Vec<String> = asked_hosts(req.uri(), req.headers()).into_iter().filter(|h| !own.contains(h)).collect();
    if hosts.is_empty() {
        return next.run(req).await;
    }
    let found: Result<Option<(Option<String>, String, bool)>, sqlx::Error> =
        sqlx::query_as("SELECT r.code, d.domain, d.seen_at IS NOT NULL FROM portal_domains d LEFT JOIN portals r ON r.page_id = d.portal_id WHERE d.domain = ANY($1) LIMIT 1").bind(&hosts).fetch_optional(&state.pool).await;
    let (code, domain, seen) = match found {
        Ok(None) => return next.run(req).await,
        Ok(Some(d)) => d,
        // Sans réponse de la base, on ne sait pas : rien n'est ouvert.
        Err(e) => return ApiError::from(e).into_response(),
    };
    let ours = req.uri().path().strip_prefix("/api/portals/domain").is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    if !ours {
        let mut res = (StatusCode::NOT_FOUND, Json(json!({ "error": "not_found" }))).into_response();
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        res.headers_mut().insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
        return res;
    }
    // Le domaine mène bien ici : l'adresse habituelle peut maintenant y renvoyer.
    if !seen && code.is_some() {
        if let Err(e) = sqlx::query("UPDATE portal_domains SET seen_at = NOW() WHERE domain = $1 AND seen_at IS NULL").bind(&domain).execute(&state.pool).await {
            tracing::warn!("portal domain {domain}: {e}");
        }
    }
    keep_visitor_cookies(req.headers_mut());
    req.extensions_mut().insert(AtDomain { code });
    next.run(req).await
}

/// Personne n'est connecté sur le domaine d'un portail : seul reste le cookie d'un mot de passe déjà donné.
fn keep_visitor_cookies(headers: &mut HeaderMap) {
    headers.remove(header::AUTHORIZATION);
    let kept: Vec<String> = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .map(str::trim)
        .filter(|c| c.starts_with(super::access::COOKIE_PREFIX))
        .map(str::to_string)
        .collect();
    headers.remove(header::COOKIE);
    if let Some(v) = HeaderValue::from_str(&kept.join("; ")).ok().filter(|_| !kept.is_empty()) {
        headers.insert(header::COOKIE, v);
    }
}

#[derive(Deserialize)]
pub struct HostQuery {
    host: String,
}

/// `GET /api/portal-host?host=…` : demandé par le serveur de l'interface, pour n'y servir que le portail.
pub async fn lookup(State(state): State<AppState>, Query(q): Query<HostQuery>) -> ApiResult<Json<Value>> {
    let host = host_name(&q.host).filter(|h| !own_hosts(&state).contains(h));
    let found: Option<bool> = sqlx::query_scalar(
        "SELECT COALESCE(portal_open(r) AND r.indexed AND r.access_mode = 'link', FALSE) FROM portal_domains d LEFT JOIN portals r ON r.page_id = d.portal_id WHERE d.domain = $1",
    )
    .bind(host)
    .fetch_optional(&state.pool)
    .await?;
    Ok(Json(json!({ "portal": found.is_some(), "indexed": found == Some(true) })))
}

pub(super) async fn of(pool: &PgPool, id: Uuid) -> ApiResult<Option<String>> {
    Ok(sqlx::query_scalar("SELECT domain FROM portal_domains WHERE portal_id = $1").bind(id).fetch_optional(pool).await?)
}

/// Le domaine, pour l'écran d'accès : `live`, une visite est déjà arrivée par lui.
pub(super) async fn describe(state: &AppState, id: Uuid) -> ApiResult<Value> {
    let d: Option<(String, bool, bool)> = sqlx::query_as("SELECT d.domain, d.seen_at IS NOT NULL, r.domain_redirect FROM portal_domains d JOIN portals r ON r.page_id = d.portal_id WHERE d.portal_id = $1").bind(id).fetch_optional(&state.pool).await?;
    Ok(json!(d.map(|(name, live, redirect)| json!({ "url": url(state, &name), "name": name, "live": live, "redirect": redirect }))))
}

/// Où mener un visiteur de l'adresse habituelle : le domaine, si le portail le veut et qu'il a déjà répondu. Jamais en
/// mode « comptes », où c'est le domaine qui renvoie ici.
pub(super) async fn redirect(state: &AppState, code: &str) -> ApiResult<Option<String>> {
    let d: Option<String> = sqlx::query_scalar(
        "SELECT d.domain FROM portal_domains d JOIN portals r ON r.page_id = d.portal_id WHERE r.code = $1 AND r.domain_redirect AND r.access_mode <> 'accounts' AND d.seen_at IS NOT NULL",
    )
    .bind(code)
    .fetch_optional(&state.pool)
    .await?;
    Ok(d.map(|d| url(state, &d)))
}

/// Adresse complète d'un domaine : même protocole et même port que l'instance, dont il partage le proxy inverse.
pub(super) fn url(state: &AppState, domain: &str) -> String {
    let base = reqwest::Url::parse(&state.base_url).ok();
    let port = base.as_ref().and_then(|u| u.port()).map(|p| format!(":{p}")).unwrap_or_default();
    format!("{}://{domain}{port}", base.as_ref().map_or("https", |u| u.scheme()))
}

/// Nom de domaine tel qu'il est tapé ou collé (« https://cours.exemple.fr/ ») ; les accents deviennent du punycode.
fn clean(given: &str) -> Option<String> {
    let given = given.trim();
    let bare = given.strip_prefix("https://").or_else(|| given.strip_prefix("http://")).unwrap_or(given);
    let u = reqwest::Url::parse(&format!("https://{bare}")).ok()?;
    if u.port().is_some() || !u.username().is_empty() || u.password().is_some() || u.path() != "/" || u.query().is_some() || u.fragment().is_some() {
        return None;
    }
    let host = u.host_str().and_then(host_name)?;
    let label = |l: &str| (1..=63).contains(&l.len()) && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    (host.len() <= 253 && host.split('.').all(label)).then_some(host)
}

#[derive(Deserialize)]
struct AssignReq {
    /// `null` ou vide : le portail n'a plus de domaine.
    domain: Option<String>,
}

/// Attribue un domaine à un portail, ou le lui retire. Réservé à l'administrateur de l'instance.
async fn assign(State(state): State<AppState>, user: AuthUser, Path(id): Path<Uuid>, headers: HeaderMap, uri: Uri, Json(b): Json<AssignReq>) -> ApiResult<Json<Value>> {
    crate::admin::require_super_admin(&user)?;
    if state.demo {
        return Err(ApiError::DemoUnavailable);
    }
    let domain = match b.domain.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => Some(clean(d).ok_or_else(|| ApiError::bad_request("portal_domain_invalid"))?),
        None => None,
    };
    // Ni l'adresse de l'instance, ni celle qui sert en ce moment : Looty n'y répondrait plus.
    if domain.as_ref().is_some_and(|d| own_hosts(&state).contains(d) || asked_hosts(&uri, &headers).contains(d)) {
        return Err(ApiError::bad_request("portal_domain_instance"));
    }
    let mut tx = state.pool.begin().await?;
    let ws: Uuid = sqlx::query_scalar("SELECT p.workspace_id FROM portals r JOIN pages p ON p.id = r.page_id WHERE r.page_id = $1").bind(id).fetch_optional(&mut *tx).await?.ok_or(ApiError::NotFound)?;
    sqlx::query("SELECT 1 FROM portals WHERE page_id = $1 FOR UPDATE").bind(id).execute(&mut *tx).await?;
    sqlx::query("UPDATE portal_domains SET portal_id = NULL WHERE portal_id = $1 AND domain IS DISTINCT FROM $2").bind(id).bind(&domain).execute(&mut *tx).await?;
    if let Some(d) = &domain {
        let done = sqlx::query(
            "INSERT INTO portal_domains (domain, portal_id, created_by) VALUES ($1, $2, $3)
             ON CONFLICT (domain) DO UPDATE SET portal_id = $2, created_by = $3, created_at = NOW(),
                seen_at = CASE WHEN portal_domains.portal_id = $2 THEN portal_domains.seen_at END WHERE portal_domains.portal_id IS NULL OR portal_domains.portal_id = $2",
        )
        .bind(d)
        .bind(id)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Err(ApiError::Conflict("portal_domain_taken".into()));
        }
    }
    tx.commit().await?;
    super::changed(&state, ws, id).await;
    Ok(Json(json!({ "domain": domain, "url": domain.as_deref().map(|d| url(&state, d)) })))
}

/// Tous les domaines connus, avec leur portail ; sans portail, un domaine ne montre rien.
async fn list(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Vec<Value>>> {
    crate::admin::require_super_admin(&user)?;
    let rows: Vec<(String, Option<Uuid>, Option<String>, Option<Uuid>, Option<String>, Option<bool>)> = sqlx::query_as(
        "SELECT d.domain, r.page_id, p.title, w.id, w.name, portal_open(r) AND p.deleted_at IS NULL FROM portal_domains d LEFT JOIN portals r ON r.page_id = d.portal_id
         LEFT JOIN pages_all p ON p.id = r.page_id LEFT JOIN workspaces w ON w.id = p.workspace_id ORDER BY d.domain",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(d, id, title, ws, ws_name, online)| {
                let portal = id.map(|id| json!({ "id": id, "title": title, "workspace_id": ws, "workspace_name": ws_name, "online": online == Some(true) }));
                json!({ "url": url(&state, &d), "domain": d, "portal": portal })
            })
            .collect(),
    ))
}

/// Oublie un domaine sans portail : s'il mène encore à Looty, il montre de nouveau l'instance entière.
async fn forget(State(state): State<AppState>, user: AuthUser, Path(domain): Path<String>) -> ApiResult<StatusCode> {
    crate::admin::require_super_admin(&user)?;
    let done = sqlx::query("DELETE FROM portal_domains WHERE domain = $1 AND portal_id IS NULL").bind(&domain).execute(&state.pool).await?;
    if done.rows_affected() == 0 { Err(ApiError::NotFound) } else { Ok(StatusCode::NO_CONTENT) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_domain_is_cleaned_or_refused() {
        for (given, want) in [
            ("cours.exemple.fr", "cours.exemple.fr"),
            (" https://Cours.Exemple.FR/ ", "cours.exemple.fr"),
            ("cours.exemple.fr.", "cours.exemple.fr"),
            ("été.exemple.fr", "xn--t-9fab.exemple.fr"),
        ] {
            assert_eq!(clean(given).as_deref(), Some(want), "{given}");
        }
        for bad in ["", "localhost", "192.168.1.4", "0x7f.1", "[::1]", "cours.exemple.fr:8443", "cours.exemple.fr/p", "a@cours.exemple.fr", "cours exemple.fr", "*.exemple.fr", "-a.fr", "a..fr", "a_b.fr", "a.fr?x", "a.fr,b.fr"] {
            assert_eq!(clean(bad), None, "{bad}");
        }
    }

    #[test]
    fn every_announced_host_counts() {
        let mut h = HeaderMap::new();
        h.append("host", "Backend:8080".parse().unwrap());
        h.append("x-forwarded-host", "looty.example.org, Cours.Example.org.:443".parse().unwrap());
        assert_eq!(asked_hosts(&"/api/x".parse().unwrap(), &h), ["cours.example.org", "looty.example.org"]);
        h.insert("host", "[::1]:8080".parse().unwrap());
        h.insert("x-forwarded-host", "10.0.0.1:3000".parse().unwrap());
        assert!(asked_hosts(&"/api/x".parse().unwrap(), &h).is_empty());
        assert_eq!(asked_hosts(&"https://a.example/x".parse().unwrap(), &HeaderMap::new()), ["a.example"]);
    }
}
