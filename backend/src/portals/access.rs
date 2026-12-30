//! Qui entre dans un portail : lien secret, mot de passe commun, ou comptes (toute l'instance, ou des personnes et
//! groupes choisis). La décision elle-même est dans `site::admit` ; ici, les réglages et ce sur quoi elle s'appuie.

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use super::domain::{AtDomain, Door};
use super::{changed, require_foreign_rights, require_publish};
use crate::access::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Durée d'un accès donné par mot de passe, sur cet appareil.
const VISIT_DAYS: i64 = 30;
const WINDOW_MINUTES: i32 = 15;
/// Échecs par adresse, puis toutes adresses confondues, avant un refus temporaire.
const IP_FAILURES: i64 = 10;
const PORTAL_FAILURES: i64 = 200;
const MAC_CONTEXT: &str = "portal-visit";

pub async fn has_password(pool: &PgPool, id: Uuid) -> ApiResult<bool> {
    Ok(sqlx::query_scalar("SELECT password_hash IS NOT NULL FROM portals WHERE page_id = $1").bind(id).fetch_one(pool).await?)
}

/// Réglages d'accès ; le détail (personnes, groupes) pour qui compose seulement.
pub async fn describe(pool: &PgPool, id: Uuid, detail: bool) -> ApiResult<Value> {
    let (mode, scope, password): (String, String, bool) = sqlx::query_as("SELECT access_mode, accounts_scope, password_hash IS NOT NULL FROM portals WHERE page_id = $1").bind(id).fetch_one(pool).await?;
    let mut v = json!({ "mode": mode });
    if !detail {
        return Ok(v);
    }
    let people: Vec<(Uuid, String, String, Option<String>)> =
        sqlx::query_as("SELECT u.id, u.name, u.email, u.avatar_url FROM portal_access a JOIN users u ON u.id = a.user_id WHERE a.portal_id = $1 ORDER BY lower(u.name)").bind(id).fetch_all(pool).await?;
    let groups: Vec<(Uuid, String, i64)> = sqlx::query_as(
        "SELECT g.id, g.name, (SELECT count(*) FROM instance_group_members m WHERE m.group_id = g.id) FROM portal_access a JOIN instance_groups g ON g.id = a.group_id WHERE a.portal_id = $1 ORDER BY lower(g.name)",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    v["scope"] = json!(scope);
    v["has_password"] = json!(password);
    v["people"] = json!(people.into_iter().map(|(id, name, email, avatar)| json!({ "id": id, "name": name, "email": email, "avatar_url": avatar })).collect::<Vec<_>>());
    v["groups"] = json!(groups.into_iter().map(|(id, name, n)| json!({ "id": id, "name": name, "member_count": n })).collect::<Vec<_>>());
    v["without_account"] = json!(crate::admin::portals_without_account(pool).await?);
    Ok(v)
}

#[derive(Deserialize)]
pub struct AccessReq {
    mode: String,
    /// Nouveau mot de passe ; absent : l'actuel reste.
    password: Option<String>,
    scope: Option<String>,
    users: Option<Vec<Uuid>>,
    groups: Option<Vec<Uuid>>,
}

/// Ce changement peut-il laisser entrer quelqu'un qui n'entrait pas ? Dans le doute, oui.
async fn widens(pool: &PgPool, id: Uuid, b: &AccessReq) -> ApiResult<bool> {
    let (mode, scope): (String, String) = sqlx::query_as("SELECT access_mode, accounts_scope FROM portals WHERE page_id = $1").bind(id).fetch_one(pool).await?;
    if mode == "link" || (mode == b.mode && mode == "password") {
        return Ok(false);
    }
    if mode != "accounts" || b.mode != "accounts" {
        return Ok(true);
    }
    if scope == "instance" {
        return Ok(false);
    }
    let known: Vec<Uuid> = sqlx::query_scalar("SELECT COALESCE(user_id, group_id) FROM portal_access WHERE portal_id = $1").bind(id).fetch_all(pool).await?;
    Ok(b.scope.as_deref() == Some("instance") || b.users.iter().chain(&b.groups).flatten().any(|x| !known.contains(x)))
}

/// Change l'accès : effet immédiat, sans nouvelle publication.
pub async fn set(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, Json(b): Json<AccessReq>) -> ApiResult<StatusCode> {
    let pool = &state.pool;
    require_publish(pool, &user, ws, id).await?;
    let scope = b.scope.as_deref().unwrap_or("instance");
    if !matches!(b.mode.as_str(), "link" | "password" | "accounts") || !matches!(scope, "instance" | "chosen") {
        return Err(ApiError::bad_request("invalid_value"));
    }
    if b.mode != "accounts" && !crate::admin::portals_without_account(pool).await? {
        return Err(ApiError::bad_request("portal_accounts_required"));
    }
    let password = b.password.as_deref().map(str::trim).filter(|p| !p.is_empty());
    if password.is_some_and(|p| !(6..=200).contains(&p.chars().count())) {
        return Err(ApiError::bad_request("portal_password_length"));
    }
    if b.mode == "password" && password.is_none() && !has_password(pool, id).await? {
        return Err(ApiError::bad_request("portal_no_password"));
    }
    if widens(pool, id, &b).await? {
        let version: Option<Uuid> = sqlx::query_scalar("SELECT current_version FROM portals r WHERE page_id = $1 AND portal_open(r)").bind(id).fetch_optional(pool).await?.flatten();
        require_foreign_rights(pool, &user, ws, version, None).await?;
    }
    let hash = match password {
        Some(p) => Some(crate::local_auth::hash_password(p.to_string()).await?),
        None => None,
    };
    let mut tx = pool.begin().await?;
    sqlx::query(
        "UPDATE portals SET access_mode = $2, accounts_scope = COALESCE($3, accounts_scope), password_hash = COALESCE($4, password_hash),
            password_rev = password_rev + CASE WHEN $4 IS NULL THEN 0 ELSE 1 END,
            indexed = indexed AND $2 = 'link', updated_at = NOW() WHERE page_id = $1",
    )
    .bind(id)
    .bind(&b.mode)
    .bind(b.scope.as_deref())
    .bind(hash)
    .execute(&mut *tx)
    .await?;
    if let Some(users) = &b.users {
        sqlx::query("DELETE FROM portal_access WHERE portal_id = $1 AND user_id IS NOT NULL").bind(id).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO portal_access (portal_id, user_id) SELECT $1, u.id FROM users u WHERE u.id = ANY($2) ON CONFLICT DO NOTHING").bind(id).bind(users).execute(&mut *tx).await?;
    }
    if let Some(groups) = &b.groups {
        sqlx::query("DELETE FROM portal_access WHERE portal_id = $1 AND group_id IS NOT NULL").bind(id).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO portal_access (portal_id, group_id) SELECT $1, g.id FROM instance_groups g WHERE g.id = ANY($2) ON CONFLICT DO NOTHING").bind(id).bind(groups).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    changed(&state, ws, id).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Personne choisie, directement ou par un groupe d'instance.
pub async fn chosen(pool: &PgPool, id: Uuid, user: Uuid) -> ApiResult<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM portal_access a WHERE a.portal_id = $1
            AND (a.user_id = $2 OR EXISTS (SELECT 1 FROM instance_group_members m WHERE m.group_id = a.group_id AND m.user_id = $2)))",
    )
    .bind(id)
    .bind(user)
    .fetch_one(pool)
    .await?)
}

/// Seuls cookies d'un visiteur sans compte (`domain::guard` ne laisse passer qu'eux sur le domaine d'un portail).
pub(super) const COOKIE_PREFIX: &str = "looty_portal_";

fn cookie_name(id: Uuid) -> String {
    format!("{COOKIE_PREFIX}{}", &id.simple().to_string()[..12])
}

fn pass(id: Uuid, rev: i32, exp: i64) -> String {
    crate::crypto::mac(MAC_CONTEXT, &format!("{id}|{rev}|{exp}"))
}

/// Le mot de passe a été donné sur cet appareil, et n'a pas changé depuis (`rev`).
pub fn unlocked(headers: &HeaderMap, id: Uuid, rev: i32) -> bool {
    let name = cookie_name(id);
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .filter(|(n, _)| *n == name)
        .filter_map(|(_, v)| v.split_once('.'))
        .any(|(exp, mac)| {
            let Ok(exp) = exp.parse::<i64>() else { return false };
            let want = pass(id, rev, exp);
            exp > chrono::Utc::now().timestamp() && want.len() == mac.len() && want.bytes().zip(mac.bytes()).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0
        })
}

#[derive(Deserialize)]
pub struct UnlockReq {
    password: String,
}

/// `POST /api/portals/{code}/unlock` : le bon mot de passe ouvre le portail à cet appareil. Essais limités.
pub async fn unlock(State(state): State<AppState>, at: Option<Extension<AtDomain>>, Path(code): Path<String>, headers: HeaderMap, Json(b): Json<UnlockReq>) -> ApiResult<Response> {
    let pool = &state.pool;
    let door = Door::new(at, &code);
    let (id, hash, rev): (Uuid, Option<String>, i32) = sqlx::query_as(
        "SELECT r.page_id, r.password_hash, r.password_rev FROM portals r JOIN pages p ON p.id = r.page_id WHERE r.code = $1 AND portal_open(r) AND r.access_mode = 'password' AND p.private_to IS NULL",
    )
    .bind(&door.code)
    .fetch_optional(pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    let (by_ip, all) = (format!("portal:{id}:{}", crate::local_auth::client_ip(&headers)), format!("portal:{id}"));
    if crate::local_auth::failures(pool, &by_ip, WINDOW_MINUTES).await? >= IP_FAILURES || crate::local_auth::failures(pool, &all, WINDOW_MINUTES).await? >= PORTAL_FAILURES {
        return Err(ApiError::Conflict("too_many_attempts".into()));
    }
    if b.password.len() > 1000 || !crate::local_auth::verify_password(b.password.trim().to_string(), hash).await {
        crate::local_auth::record(pool, &[&by_ip, &all]).await;
        return Err(ApiError::bad_request("portal_wrong_password"));
    }
    let exp = chrono::Utc::now().timestamp() + VISIT_DAYS * 86_400;
    let secure = if state.base_url.starts_with("https://") { "; Secure" } else { "" };
    let cookie = format!("{}={exp}.{}; Path={}; Max-Age={}; HttpOnly; SameSite=Lax{secure}", cookie_name(id), pass(id, rev, exp), door.base(), VISIT_DAYS * 86_400);
    let mut res = StatusCode::NO_CONTENT.into_response();
    res.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_str(&cookie).map_err(|e| ApiError::Internal(e.to_string()))?);
    Ok(res)
}
