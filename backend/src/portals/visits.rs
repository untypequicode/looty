//! Visites d'un portail : un compteur par jour et par document, sans rien garder du visiteur (ni adresse, ni
//! cookie, ni compte). On ne peut donc pas en déduire un nombre de personnes.

use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use super::{require_compose, unreadable_keys};
use crate::access::{level, AuthUser};
use crate::error::ApiResult;
use crate::state::AppState;

const KEEP_DAYS: i32 = 365;

/// Compte une arrivée (`key` vide) ou une lecture. Qui compose le portail ne compte pas. Un échec ne gêne pas la lecture.
pub(super) async fn count(pool: &PgPool, portal: Uuid, key: &str, user: Option<Uuid>) {
    if let Some(u) = user {
        if crate::access::page_level(pool, u, portal).await.is_ok_and(|a| a.2 >= level::EDIT) {
            return;
        }
    }
    let r = sqlx::query("INSERT INTO portal_visits (portal_id, key) VALUES ($1, $2) ON CONFLICT (portal_id, day, key) DO UPDATE SET count = portal_visits.count + 1").bind(portal).bind(key).execute(pool).await;
    if let Err(e) = r {
        tracing::warn!("portal visits: {e}");
    }
}

#[derive(Deserialize)]
pub(super) struct Range {
    #[serde(default)]
    days: Option<i32>,
}

/// Visites et lectures par jour, et documents les plus lus, pour qui compose.
pub(super) async fn show(State(state): State<AppState>, user: AuthUser, Path((ws, id)): Path<(Uuid, Uuid)>, Query(q): Query<Range>) -> ApiResult<Json<Value>> {
    let pool = &state.pool;
    require_compose(pool, &user, ws, id).await?;
    let days = q.days.unwrap_or(30).clamp(7, KEEP_DAYS);
    let rows: Vec<(NaiveDate, i64, i64)> = sqlx::query_as(
        "SELECT d::date, COALESCE(SUM(v.count) FILTER (WHERE v.key = ''), 0)::bigint, COALESCE(SUM(v.count) FILTER (WHERE v.key <> ''), 0)::bigint
         FROM generate_series(CURRENT_DATE - ($2 - 1), CURRENT_DATE, INTERVAL '1 day') d LEFT JOIN portal_visits v ON v.portal_id = $1 AND v.day = d::date
         GROUP BY d ORDER BY d",
    )
    .bind(id)
    .bind(days)
    .fetch_all(pool)
    .await?;
    // Titre de la version gardée la plus récente : c'est celui que les visiteurs ont lu.
    let top: Vec<(String, i64, Option<String>)> = sqlx::query_as(
        "SELECT v.key, SUM(v.count)::bigint, (SELECT i.title FROM portal_items i JOIN portal_versions x ON x.id = i.version_id WHERE i.portal_id = $1 AND i.key = v.key ORDER BY x.number DESC LIMIT 1)
         FROM portal_visits v WHERE v.portal_id = $1 AND v.key <> '' AND v.day > CURRENT_DATE - $2 GROUP BY v.key ORDER BY 2 DESC, 1 LIMIT 20",
    )
    .bind(id)
    .bind(days)
    .fetch_all(pool)
    .await?;
    // Ouvert par des visiteurs, mais pas lisible dans son espace par cette personne : compté, sans titre.
    let hidden = unreadable_keys(pool, user.id, id, top.iter().map(|t| t.0.clone()).collect()).await?;
    Ok(Json(json!({
        "days": rows.iter().map(|(d, visits, reads)| json!({ "day": d, "visits": visits, "reads": reads })).collect::<Vec<_>>(),
        "visits": rows.iter().map(|r| r.1).sum::<i64>(),
        "reads": rows.iter().map(|r| r.2).sum::<i64>(),
        "top": top
            .into_iter()
            .map(|(key, count, title)| if hidden.contains(&key) { json!({ "key": key, "count": count, "title": null, "unreadable": true }) } else { json!({ "key": key, "count": count, "title": title }) })
            .collect::<Vec<_>>(),
    })))
}

pub(crate) async fn prune(pool: &PgPool) {
    if let Err(e) = sqlx::query("DELETE FROM portal_visits WHERE day <= CURRENT_DATE - $1").bind(KEEP_DAYS).execute(pool).await {
        tracing::warn!("portal visits: {e}");
    }
}
