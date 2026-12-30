//! Projet « site » montré dans un portail : ses fichiers figés, servis isolés (CSP `sandbox` sans origine) comme les
//! sites publiés. Dans ce bac à sable, le navigateur n'envoie aucun cookie : chaque adresse porte donc un laissez-passer
//! qui dit seulement *qui* demande. L'entrée elle-même est revérifiée à chaque fichier, par la même règle (`site::admit`).

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Extension,
};
use uuid::Uuid;

use super::domain::{AtDomain, Door};
use super::site::{admit, Opened};
use super::store;
use crate::access::AuthUser;
use crate::error::ApiResult;
use crate::state::AppState;

const PASS_HOURS: i64 = 6;
const MAC_CONTEXT: &str = "portal-site";

fn sign(code: &str, who: &str, exp: i64) -> String {
    crate::crypto::mac(MAC_CONTEXT, &format!("{code}|{who}|{exp}"))
}

/// Laissez-passer de cette visite : le compte connecté, ou la version du mot de passe déjà donné.
pub(super) fn pass(code: &str, user: Option<Uuid>, password_rev: Option<i32>) -> String {
    let who = match (user, password_rev) {
        (Some(u), _) => format!("u{}", u.simple()),
        (None, Some(r)) => format!("p{r}"),
        (None, None) => "a".into(),
    };
    let exp = chrono::Utc::now().timestamp() + PASS_HOURS * 3600;
    format!("{who}.{exp}.{}", sign(code, &who, exp))
}

/// Ce que dit un laissez-passer valable : (compte, version du mot de passe).
fn read(code: &str, pass: &str) -> Option<(Option<Uuid>, Option<i32>)> {
    let mut parts = pass.splitn(3, '.');
    let (who, exp, mac) = (parts.next()?, parts.next()?.parse::<i64>().ok()?, parts.next()?);
    let want = sign(code, who, exp);
    let same = want.len() == mac.len() && want.bytes().zip(mac.bytes()).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0;
    if !same || exp < chrono::Utc::now().timestamp() {
        return None;
    }
    match who.split_at_checked(1)? {
        ("a", _) => Some((None, None)),
        ("p", rev) => Some((None, Some(rev.parse().ok()?))),
        ("u", id) => Some((Some(Uuid::parse_str(id).ok()?), None)),
        _ => None,
    }
}

fn missing() -> Response {
    let mut r = (StatusCode::NOT_FOUND, "Not found").into_response();
    isolate(r.headers_mut());
    r
}

fn isolate(h: &mut HeaderMap) {
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("sandbox allow-scripts allow-forms allow-popups allow-modals allow-downloads allow-popups-to-escape-sandbox; frame-ancestors 'self'"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("SAMEORIGIN"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    // Le site n'a pas d'origine : sans cela, ni ses modules JavaScript ni ses propres données ne se chargeraient. Le
    // laissez-passer, pas l'origine, protège le contenu.
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
}

/// `GET /api/portals/{code}/sites/{key}/{pass}/{*path}`
pub(super) async fn serve(State(state): State<AppState>, at: Option<Extension<AtDomain>>, Path((given, key, pass, path)): Path<(String, String, String, String)>, headers: HeaderMap) -> ApiResult<Response> {
    // Le laissez-passer est signé pour le vrai code : celui d'un portail n'ouvre pas le domaine d'un autre.
    let Door { code, at_domain } = Door::new(at, &given);
    let Some((uid, rev)) = read(&code, &pass).filter(|(uid, _)| !(at_domain && uid.is_some())) else { return Ok(missing()) };
    let user = match uid {
        Some(id) => sqlx::query_scalar::<_, bool>("SELECT is_super_admin FROM users WHERE id = $1 AND NOT is_suspended").bind(id).fetch_optional(&state.pool).await?.map(|is_super_admin| AuthUser { id, is_super_admin }),
        None => None,
    };
    let Ok(visit) = admit(&state.pool, user.as_ref(), &code, Opened::Rev(rev)).await else { return Ok(missing()) };
    let clean = path.trim_matches('/');
    for name in [clean.to_string(), format!("{clean}/index.html"), format!("{clean}.html")] {
        let found: Option<(String, String)> = sqlx::query_as(
            "SELECT a.blob_hash, a.mime FROM portal_items i JOIN portal_assets a ON a.portal_id = i.portal_id AND a.content_hash = i.content_hash WHERE i.version_id = $1 AND i.key = $2 AND a.name = $3",
        )
        .bind(visit.version)
        .bind(&key)
        .bind(format!("site/{name}"))
        .fetch_optional(&state.pool)
        .await?;
        let Some((hash, mime)) = found else { continue };
        // Dossier demandé sans barre finale : ses liens relatifs en dépendent.
        if name.ends_with("/index.html") && name != clean && !path.ends_with('/') {
            let last = clean.rsplit('/').next().unwrap_or(clean);
            let mut r = (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, format!("{last}/"))]).into_response();
            isolate(r.headers_mut());
            return Ok(r);
        }
        let mut r = crate::upload::serve_path(&store::blob(visit.portal, &hash), &mime, &hash, None, false, &headers).await?;
        let text = mime.starts_with("text/") || matches!(mime.as_str(), "application/javascript" | "application/json" | "image/svg+xml");
        if let (true, Ok(v)) = (text, HeaderValue::from_str(&format!("{mime}; charset=utf-8"))) {
            r.headers_mut().insert(header::CONTENT_TYPE, v);
        }
        // Un fichier envoyé en HTML se télécharge d'ordinaire ; ici, l'isolement permet de l'afficher.
        r.headers_mut().remove(header::CONTENT_DISPOSITION);
        isolate(r.headers_mut());
        return Ok(r);
    }
    Ok(missing())
}
