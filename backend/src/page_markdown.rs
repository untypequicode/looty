//! Texte d'une page en Markdown, pour les scripts et la CLI (ADR 0038).

use axum::{
    extract::{Path, State},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::access::{require_page_read, require_page_write, AuthUser, PageAccess};
use crate::ai_pages::Op;
use crate::ai_tools::{self, Change};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

const MAX_MARKDOWN: usize = 500_000;

pub fn routes() -> Router<AppState> {
    Router::new().route("/{page_id}/markdown", get(read).put(write))
}

/// Une présentation ou un portail n'affiche pas le texte de sa page : le lire ou l'écrire ici tromperait.
async fn require_text(state: &AppState, page_id: Uuid) -> ApiResult<()> {
    let view: String = sqlx::query_scalar("SELECT default_view FROM pages WHERE id = $1").bind(page_id).fetch_one(&state.pool).await?;
    match view.as_str() {
        "slides" => Err(ApiError::bad_request("page_is_a_presentation")),
        "portal" => Err(ApiError::bad_request("page_is_a_portal")),
        _ => Ok(()),
    }
}

async fn read(State(state): State<AppState>, user: AuthUser, Path(page_id): Path<Uuid>) -> ApiResult<Json<Value>> {
    let (workspace_id, _, access) = require_page_read(&state.pool, &user, page_id).await?;
    require_text(&state, page_id).await?;
    let (title, markdown, omitted) = ai_tools::page_reading(&state.pool, page_id).await?;
    Ok(Json(json!({ "id": page_id, "workspace_id": workspace_id, "title": title, "can_edit": access == PageAccess::Write, "markdown": markdown, "omitted": omitted })))
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Replace,
    Append,
}

#[derive(Deserialize)]
struct WriteBody {
    markdown: String,
    mode: Mode,
    /// Texte lu avant de le modifier : si la page a changé depuis, rien n'est écrit.
    expected: Option<String>,
}

async fn write(State(state): State<AppState>, user: AuthUser, Path(page_id): Path<Uuid>, Json(body): Json<WriteBody>) -> ApiResult<Json<Value>> {
    let (workspace_id, _) = require_page_write(&state.pool, &user, page_id).await?;
    require_text(&state, page_id).await?;
    if body.markdown.len() > MAX_MARKDOWN {
        return Err(ApiError::bad_request("markdown_too_large"));
    }
    let op = match body.mode {
        Mode::Replace => Op::Replace,
        Mode::Append => Op::Append,
    };
    // `VIA` : l'historique dit que le texte vient de l'API, et un remplacement qui perdrait une image ou un
    // commentaire est refusé, comme pour un client MCP.
    crate::activity::VIA
        .scope("API".into(), async {
            ai_tools::change_if_unchanged(&state.pool, &user, page_id, Change::Text(op, &body.markdown), body.expected.as_deref()).await?;
            crate::page::announce_edit(&state, page_id, user.id).await;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(json!({ "id": page_id, "workspace_id": workspace_id })))
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, http::Request};
    use serde_json::{json, Value};
    use sqlx::PgPool;
    use tower::ServiceExt;
    use uuid::Uuid;

    use crate::access::hash_token;

    struct Api {
        app: axum::Router,
        pool: PgPool,
        ws: Uuid,
        ana: Uuid,
    }

    impl Api {
        async fn new(pool: PgPool) -> Api {
            let app = crate::app(crate::state::AppState::new(pool.clone(), "http://localhost".into()));
            let ana = Self::user(&pool, "ana").await;
            let ws: Uuid = sqlx::query_scalar("INSERT INTO workspaces (name) VALUES ('Team') RETURNING id").fetch_one(&pool).await.unwrap();
            sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, 'owner')").bind(ws).bind(ana.to_string()).execute(&pool).await.unwrap();
            Api { app, pool, ws, ana }
        }
        async fn user(pool: &PgPool, name: &str) -> Uuid {
            sqlx::query_scalar("INSERT INTO users (email, name) VALUES ($1, $2) RETURNING id").bind(format!("{name}@example.org")).bind(name).fetch_one(pool).await.unwrap()
        }
        async fn token(&self, who: Uuid, access: &str, spaces: Option<Vec<Uuid>>) -> String {
            let raw = format!("looty_{}", Uuid::new_v4().simple());
            sqlx::query("INSERT INTO api_tokens (user_id, name, token_hash, scope, access, workspace_ids) VALUES ($1, 't', $2, 'api', $3, $4)")
                .bind(who).bind(hash_token(&raw)).bind(access).bind(spaces).execute(&self.pool).await.unwrap();
            raw
        }
        async fn page(&self, content: Option<&str>, view: &str) -> Uuid {
            sqlx::query_scalar("INSERT INTO pages (workspace_id, title, created_by, content, default_view) VALUES ($1, 'Notes', $2, $3, $4) RETURNING id")
                .bind(self.ws).bind(self.ana).bind(content).bind(view).fetch_one(&self.pool).await.unwrap()
        }
        async fn call(&self, token: &str, method: &str, page: Uuid, body: Option<Value>) -> (u16, Value) {
            let req = Request::builder().method(method).uri(format!("/api/pages/{page}/markdown")).header("content-type", "application/json").header("authorization", format!("Bearer {token}"));
            let res = self.app.clone().oneshot(req.body(body.map(|b| Body::from(b.to_string())).unwrap_or_else(Body::empty)).unwrap()).await.unwrap();
            let status = res.status().as_u16();
            let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
            (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
        }
    }

    #[sqlx::test]
    async fn markdown_is_written_appended_and_read_back(pool: PgPool) {
        let api = Api::new(pool).await;
        let (tok, page) = (api.token(api.ana, "write", None).await, api.page(None, "doc").await);
        let (status, body) = api.call(&tok, "PUT", page, Some(json!({ "markdown": "# Hello\n\n- one\n- **two**", "mode": "replace" }))).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(api.call(&tok, "PUT", page, Some(json!({ "markdown": "The end", "mode": "append" }))).await.0, 200);
        let (_, got) = api.call(&tok, "GET", page, None).await;
        let md = got["markdown"].as_str().unwrap();
        assert!(md.contains("# Hello") && md.contains("- **two**") && md.trim_end().ends_with("The end"), "{md}");
        assert_eq!((got["title"].as_str(), got["can_edit"].as_bool()), (Some("Notes"), Some(true)));
        let via: Option<String> = sqlx::query_scalar("SELECT via FROM page_activities WHERE page_id = $1 LIMIT 1").bind(page).fetch_one(&api.pool).await.unwrap();
        assert_eq!(via.as_deref(), Some("API"));
        assert_eq!(api.call(&tok, "PUT", page, Some(json!({ "markdown": "x" }))).await.0, 422, "the mode is never guessed");
    }

    #[sqlx::test]
    async fn a_replacement_never_drops_an_image_silently(pool: PgPool) {
        let api = Api::new(pool).await;
        let tok = api.token(api.ana, "write", None).await;
        let page = api.page(Some("<p>Hi</p><img src=\"/uploads/a.png\">"), "doc").await;
        let (status, _) = api.call(&tok, "PUT", page, Some(json!({ "markdown": "gone", "mode": "replace" }))).await;
        assert_eq!(status, 409);
        let content: String = sqlx::query_scalar("SELECT content FROM pages WHERE id = $1").bind(page).fetch_one(&api.pool).await.unwrap();
        assert!(content.contains("a.png"));
    }

    #[sqlx::test]
    async fn a_text_changed_meanwhile_is_not_overwritten(pool: PgPool) {
        let api = Api::new(pool).await;
        let (tok, page) = (api.token(api.ana, "write", None).await, api.page(None, "doc").await);
        let put = |text: &str, expected: Option<&Value>| json!({ "markdown": text, "mode": "replace", "expected": expected });
        assert_eq!(api.call(&tok, "PUT", page, Some(put("# One\n\n- a\n- b", None))).await.0, 200);
        let read = api.call(&tok, "GET", page, None).await.1["markdown"].clone();
        assert_eq!(api.call(&tok, "PUT", page, Some(put("Two", Some(&read)))).await.0, 200, "the text as it was read is accepted");
        let (status, body) = api.call(&tok, "PUT", page, Some(put("Three", Some(&read)))).await;
        assert!(status == 409 && body["error"].as_str().unwrap().starts_with("page_changed_meanwhile"), "{status} {body}");
        assert!(api.call(&tok, "GET", page, None).await.1["markdown"].as_str().unwrap().contains("Two"));
    }

    #[sqlx::test]
    async fn rights_and_token_limits_apply(pool: PgPool) {
        let api = Api::new(pool).await;
        let page = api.page(None, "doc").await;
        let write = Some(json!({ "markdown": "x", "mode": "append" }));
        let zed = Api::user(&api.pool, "zed").await;
        let stranger = api.token(zed, "write", None).await;
        assert!(matches!(api.call(&stranger, "GET", page, None).await.0, 403 | 404));
        assert!(matches!(api.call(&stranger, "PUT", page, write.clone()).await.0, 403 | 404));
        let read_only = api.token(api.ana, "read", None).await;
        assert_eq!(api.call(&read_only, "GET", page, None).await.0, 200);
        assert_eq!(api.call(&read_only, "PUT", page, write.clone()).await.0, 403);
        let elsewhere = api.token(api.ana, "write", Some(vec![Uuid::new_v4()])).await;
        assert_eq!(api.call(&elsewhere, "PUT", page, write.clone()).await.0, 403);
        let here = api.token(api.ana, "write", Some(vec![api.ws])).await;
        assert_eq!(api.call(&here, "PUT", page, write.clone()).await.0, 200);
        let deck = api.page(None, "slides").await;
        assert_eq!(api.call(&here, "PUT", deck, write).await.0, 400);
    }
}
