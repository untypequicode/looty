//! Registre des outils MCP et contrôle commun (ADR 0027).
//!
//! Chaque outil déclare son **niveau** (lecture, écriture, publication), qui décide du contrôle appliqué, et ses
//! **références** : les arguments qui désignent un élément de Looty. `run` les résout toutes avant d'exécuter
//! l'outil, qui ne reçoit donc que des éléments à la portée du jeton. Ajouter un outil, c'est ajouter une entrée à
//! `TOOLS` ; des tests refusent une référence non déclarée et un outil d'écriture sans contrôle de droits.

use axum::extract::{Path, State};
use axum::Json;
use chrono::{DateTime, Duration, Utc};
use futures::future::BoxFuture;
use rmcp::model::{Tool as Definition, ToolAnnotations};
use serde_json::{json, Map, Value};
use sqlx::PgPool;
use uuid::Uuid;

use super::{agreements, attachments, authoring, files, images, reading, Client};
use crate::access::{level, member_perms, require_member_or_guest, require_page_read, require_page_write, require_perm, visible_pages, PageAccess};
use crate::ai_pages::{self, Block, Inline, Op};
use crate::ai_tools::{self, Change};
use crate::error::{ApiError, ApiResult};
use crate::portals::client as portals;
use crate::state::AppState;

/// Texte accepté dans un appel (une page entière tient largement).
const MAX_MARKDOWN: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Le jeton suffit.
    Read,
    /// Accord d'écriture en cours pour ce jeton et cet espace.
    Write,
    /// Rend un contenu visible hors de Looty : l'outil propose, la personne accepte, Looty publie ce qu'il a
    /// montré. Toujours vrai pour un portail (ADR 0028) ; un ajout à une page publique y passe par
    /// `Tool::publishes`.
    Publish,
}

/// Ce que désigne un argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Workspace,
    Page,
    Board,
    Column,
    Task,
    Event,
    Project,
    Portal,
    /// Élément de la structure d'un portail.
    PortalItem,
    /// Entraînement : QCM, questionnaire, fiches ou synthèse.
    Training,
}

struct Ref {
    arg: &'static str,
    kind: Kind,
    required: bool,
    /// Plus d'un : l'argument est une liste, dont chaque identifiant est vérifié comme les autres.
    max: usize,
}

const fn need(arg: &'static str, kind: Kind) -> Ref {
    Ref { arg, kind, required: true, max: 1 }
}
const fn need_all(arg: &'static str, kind: Kind, max: usize) -> Ref {
    Ref { arg, kind, required: true, max }
}
const fn maybe(arg: &'static str, kind: Kind) -> Ref {
    Ref { arg, kind, required: false, max: 1 }
}

/// Élément désigné par un argument, déjà vérifié : il est dans un espace du jeton et n'est pas un élément
/// personnel hors de sa portée.
#[derive(Clone, Copy)]
struct Place {
    arg: &'static str,
    id: Uuid,
    workspace: Uuid,
}

pub struct Call<'a> {
    pub(super) state: &'a AppState,
    pub(super) client: &'a Client,
    pub(super) args: &'a Map<String, Value>,
    places: Vec<Place>,
}

type Fut<'a, T> = BoxFuture<'a, ApiResult<T>>;
type Run = for<'a> fn(&'a Call<'a>) -> Fut<'a, Value>;
type Check = for<'a> fn(&'a Call<'a>) -> Fut<'a, ()>;
type Test = for<'a> fn(&'a Call<'a>) -> Fut<'a, bool>;

/// Comment un appel devient une proposition de publication.
struct Publishes {
    /// La cible est-elle déjà visible hors de Looty ? (toujours vrai pour un outil de niveau `Publish`)
    when: Test,
    /// Garde la proposition et renvoie son identifiant (`agreements::propose`).
    propose: for<'a> fn(&'a Call<'a>) -> Fut<'a, Uuid>,
    /// Ce que le client doit dire et faire ensuite ; `{url}` est remplacé par le lien à donner.
    answer: &'static str,
}

pub struct Tool {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    level: Level,
    /// Ajoute le résumé de la syntaxe des pages à la description.
    writes_page: bool,
    schema: fn() -> Value,
    refs: &'static [Ref],
    /// Droit de la personne, et refus propres à l'outil, vérifiés avant de demander un accord : une demande
    /// n'existe que si la personne pourrait écrire là elle-même. Obligatoire pour écrire ou publier.
    allowed: Option<Check>,
    publishes: Option<Publishes>,
    run: Run,
}

macro_rules! f {
    ($f:path) => {
        |c| Box::pin($f(c))
    };
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}
fn id(what: &str) -> Value {
    json!({ "type": "string", "format": "uuid", "description": what })
}
fn text(what: &str) -> Value {
    json!({ "type": "string", "description": what })
}

const DATE: &str = "RFC 3339 date and time with an offset (2027-01-15T14:00:00+01:00), or a day alone (2027-01-15)";

const TEXT_PROPOSED: &str = "Not written yet: this page is public, so the exact text was put aside for the person to read. Give them this link: {url}\nLooty writes the text itself if they accept, within 24 hours. Do not send it again and do not say the page has changed; read the page to see whether they accepted.";
const PORTAL_PROPOSED: &str = "Not published yet: only the person can put a portal online. Give them this link: {url}\nThey sign in to Looty, see exactly what visitors will read, untick what should wait, and publish or refuse within 24 hours. Do not say the portal is online; read_portal gives its published_version.";

pub static TOOLS: &[Tool] = &[
    Tool {
        name: "list_workspaces",
        title: "List workspaces",
        description: "List the workspaces this token can read, with what the person may edit in each and until when this client may write there.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({}), &[]),
        refs: &[],
        allowed: None,
        publishes: None,
        run: f!(list_workspaces),
    },
    Tool {
        name: "search",
        title: "Search",
        description: "Search pages, tasks, boards, projects and events by words in their title or text (accents and case ignored; `#word` searches keywords). Searches every workspace of the token unless workspace_id is given.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "query": text("Words to look for"), "workspace_id": id("Limit the search to this workspace") }), &["query"]),
        refs: &[maybe("workspace_id", Kind::Workspace)],
        allowed: None,
        publishes: None,
        run: f!(search),
    },
    Tool {
        name: "list_pages",
        title: "List pages",
        description: "List the pages of a workspace (id, parent, title, length, last change), 250 at a time: call again with `start` set to the returned `next_start`. In a large workspace, list a branch with `parent_page_id` and `depth`. `public` means the page has a public link: anyone with it can read the page. `portal` marks a portal, a small website made from the workspace: see read_portal.",
        level: Level::Read,
        writes_page: false,
        schema: || {
            object(
                json!({
                    "workspace_id": id("Workspace"), "parent_page_id": id("Only the pages under this one"),
                    "depth": { "type": "integer", "minimum": 1, "description": "Levels to go down: 1 lists only the direct sub-pages (default: all)" },
                    "start": { "type": "integer", "minimum": 0, "description": "Page to start from (default 0)" }
                }),
                &["workspace_id"],
            )
        },
        refs: &[need("workspace_id", Kind::Workspace), maybe("parent_page_id", Kind::Page)],
        allowed: None,
        publishes: None,
        run: f!(reading::list_pages),
    },
    Tool {
        name: "read_page",
        title: "Read a page",
        description: "Read a page as Markdown. `not_shown` lists what the page holds and Markdown cannot carry (images, embeds…); `images` numbers its images with their description and `type` (image/png, image/svg+xml…), see read_page_image; one marked `outside_looty` is hosted on another site and cannot be fetched. `attachments` numbers the PDF and drawings placed in the page, and the images and PDF its text links to, see read_page_attachment; one marked `missing` is named by the page but Looty does not have the file. `latex_macros` gives the workspace's own LaTeX commands when the page uses them. A long page comes in parts: call again with `start` set to the returned `next_start`.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "page_id": id("Page"), "start": { "type": "integer", "minimum": 0, "description": "Character to start from (default 0)" } }), &["page_id"]),
        refs: &[need("page_id", Kind::Page)],
        allowed: None,
        publishes: None,
        run: f!(reading::read_page),
    },
    Tool {
        name: "read_pages",
        title: "Read several pages",
        description: "Read up to 20 pages of one workspace in a single call, as read_page does. Pages that do not fit in the answer are listed in `not_read`, and the last one read may have a `next_start` for read_page.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "page_ids": { "type": "array", "items": { "type": "string", "format": "uuid" }, "minItems": 1, "maxItems": reading::MANY, "description": "Pages, in the order to read them" } }), &["page_ids"]),
        refs: &[need_all("page_ids", Kind::Page, reading::MANY)],
        allowed: None,
        publishes: None,
        run: f!(reading::read_pages),
    },
    Tool {
        name: "read_page_image",
        title: "See an image of a page",
        description: "Get an image of a page (PNG, JPEG, GIF or WebP, 4 MB at most; an SVG drawing comes as its source, in `svg`, in parts of 60,000 characters: call again with `start` set to the returned `next_start`; or give `as_png` to get it drawn as one image, quicker for a large drawing), by its number in the `images` of read_page. In the text, images appear in the same order as `[bloc non textuel : image]`.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "page_id": id("Page"), "number": { "type": "integer", "minimum": 1, "description": "Which image (default 1)" }, "start": { "type": "integer", "minimum": 0, "description": "SVG only: character to start from (default 0)" }, "as_png": { "type": "boolean", "description": "SVG only: get it drawn as a PNG image instead of its source" } }), &["page_id"]),
        refs: &[need("page_id", Kind::Page)],
        allowed: None,
        publishes: None,
        run: f!(reading::read_page_image),
    },
    Tool {
        name: "read_page_attachment",
        title: "Read a PDF or drawing of a page",
        description: "Read a PDF or a drawing placed in a page, by its number in the `attachments` of read_page. A PDF gives its text page by page (a scan without a text layer cannot be read); a drawing gives the texts of its shapes and the arrows between them, or with `as_png` an image of it (handwriting, sketches); an image linked from the text (an SVG drawing, a photo) comes as with read_page_image. A long text comes in parts: call again with `start` set to the returned `next_start`.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "page_id": id("Page"), "number": { "type": "integer", "minimum": 1, "description": "Which attachment (default 1)" }, "start": { "type": "integer", "minimum": 0, "description": "Character to start from (default 0)" }, "as_png": { "type": "boolean", "description": "A drawing, or a linked SVG: get it drawn as a PNG image" } }), &["page_id"]),
        refs: &[need("page_id", Kind::Page)],
        allowed: None,
        publishes: None,
        run: f!(attachments::read),
    },
    Tool {
        name: "page_writing_guide",
        title: "How to write a page",
        description: "The exact syntax pages accept: Markdown, tables, callouts, LaTeX formulas, Mermaid and D2 diagrams, and Looty graphs. Read it before create_page or append_to_page when the text has more than headings, lists and links.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({}), &[]),
        refs: &[],
        allowed: None,
        publishes: None,
        run: f!(page_writing_guide),
    },
    Tool {
        name: "check_page_text",
        title: "Check a text before writing it",
        description: "Check Markdown without writing anything: LaTeX that would show as an error (unknown command, unclosed brace or environment…), blocks never closed or unknown, images and HTML a page does not take. Common mistakes only. With `page_id`, macros defined in that page count. The tools that write a page give the same list in `problems`, after writing.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "workspace_id": id("Workspace, for its LaTeX macros"), "markdown": text("Text to check"), "page_id": id("Page it would be added to") }), &["workspace_id", "markdown"]),
        refs: &[need("workspace_id", Kind::Workspace), maybe("page_id", Kind::Page)],
        allowed: None,
        publishes: None,
        run: f!(check_text),
    },
    Tool {
        name: "list_boards",
        title: "List boards",
        description: "List the boards of a workspace with their columns (the column ids are needed to create or move a task).",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "workspace_id": id("Workspace") }), &["workspace_id"]),
        refs: &[need("workspace_id", Kind::Workspace)],
        allowed: None,
        publishes: None,
        run: f!(list_boards),
    },
    Tool {
        name: "read_board",
        title: "Read a board",
        description: "Read a board: its columns and their tasks (title, due date, priority, people, labels), without the descriptions.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "board_id": id("Board") }), &["board_id"]),
        refs: &[need("board_id", Kind::Board)],
        allowed: None,
        publishes: None,
        run: f!(read_board),
    },
    Tool {
        name: "read_task",
        title: "Read a task",
        description: "Read a task: description, dates, priority, people, labels and subtasks.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "task_id": id("Task") }), &["task_id"]),
        refs: &[need("task_id", Kind::Task)],
        allowed: None,
        publishes: None,
        run: f!(read_task),
    },
    Tool {
        name: "list_events",
        title: "List events",
        description: "List the events of a workspace's calendars between two dates (default: the next 30 days, at most 366 days). Repeated events appear once per occurrence.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "workspace_id": id("Workspace"), "from": text(DATE), "to": text(DATE) }), &["workspace_id"]),
        refs: &[need("workspace_id", Kind::Workspace)],
        allowed: None,
        publishes: None,
        run: f!(list_events),
    },
    Tool {
        name: "read_event",
        title: "Read an event",
        description: "Read a calendar event: dates, place, repetition and description.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "event_id": id("Event") }), &["event_id"]),
        refs: &[need("event_id", Kind::Event)],
        allowed: None,
        publishes: None,
        run: f!(read_event),
    },
    Tool {
        name: "list_projects",
        title: "List projects",
        description: "List the projects of a workspace (LaTeX and Typst documents, notebooks, small websites).",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "workspace_id": id("Workspace") }), &["workspace_id"]),
        refs: &[need("workspace_id", Kind::Workspace)],
        allowed: None,
        publishes: None,
        run: f!(list_projects),
    },
    Tool {
        name: "read_project",
        title: "Read a project",
        description: "Read a project's kind, main settings, the page that carries it, and the list of its files (see read_project_file).",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "project_id": id("Project") }), &["project_id"]),
        refs: &[need("project_id", Kind::Project)],
        allowed: None,
        publishes: None,
        run: f!(read_project),
    },
    Tool {
        name: "read_project_file",
        title: "Read a project file",
        description: "Read a text file of a project, by its path (see read_project). An image of the project comes as with read_page_image. A notebook (.ipynb) comes as a list of cells without their outputs. A long file comes in parts of 60,000 characters, or `length`: call again with `start` set to the returned `next_start`; `total_chars` gives the whole size.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "project_id": id("Project"), "path": text("Path of the file, like main.tex or data/results.csv"), "start": { "type": "integer", "minimum": 0, "description": "Character to start from (default 0)" }, "length": { "type": "integer", "minimum": 1000, "maximum": 60000, "description": "Characters to return at most (default 60000)" }, "as_png": { "type": "boolean", "description": "An SVG image of the project: get it drawn as a PNG image" } }), &["project_id", "path"]),
        refs: &[need("project_id", Kind::Project)],
        allowed: None,
        publishes: None,
        run: f!(files::read),
    },
    Tool {
        name: "create_page",
        title: "Create a page",
        description: "Create a page in a workspace, at the root or under another page. Under a portal, it becomes one of the portal's own pages. Members of the workspace can see it; it has no public link.",
        level: Level::Write,
        writes_page: true,
        schema: || object(json!({ "workspace_id": id("Workspace"), "title": text("Title, without Markdown"), "markdown": text("Content of the page"), "inside_item_id": id("Put it at the end of this item of a portal, a section for example; it becomes one of the portal's own pages. Instead of parent_page_id"), "parent_page_id": id("Create it under this page") }), &["workspace_id", "title", "markdown"]),
        refs: &[need("workspace_id", Kind::Workspace), maybe("parent_page_id", Kind::Page), maybe("inside_item_id", Kind::PortalItem)],
        allowed: Some(f!(can_create_page)),
        publishes: None,
        run: f!(create_page),
    },
    Tool {
        name: "create_pages",
        title: "Create several pages",
        description: "Create up to 30 pages at once, with their hierarchy: `under` puts a page under an earlier page of the same list, by its number counted from 1. Without `under`, a page goes under parent_page_id, or at the root.",
        level: Level::Write,
        writes_page: true,
        schema: || object(json!({ "workspace_id": id("Workspace"), "inside_item_id": id("Put it at the end of this item of a portal, a section for example; it becomes one of the portal's own pages. Instead of parent_page_id"), "parent_page_id": id("Create them under this page"), "pages": { "type": "array", "minItems": 1, "maxItems": authoring::MAX_PAGES, "items": object(json!({ "title": text("Title, without Markdown"), "markdown": text("Content of the page; empty for a page that only groups others"), "under": { "type": "integer", "minimum": 1, "description": "Number of an earlier page of this list" } }), &["title"]) } }), &["workspace_id", "pages"]),
        refs: &[need("workspace_id", Kind::Workspace), maybe("parent_page_id", Kind::Page), maybe("inside_item_id", Kind::PortalItem)],
        allowed: Some(f!(can_create_pages)),
        publishes: None,
        run: f!(authoring::create_pages),
    },
    Tool {
        name: "append_to_page",
        title: "Add text to a page",
        description: "Add text at the end of a page; what is already there stays as it is. If the page has a public link, the text is only proposed: the person reads it in Looty and accepts or refuses.",
        level: Level::Write,
        writes_page: true,
        schema: || object(json!({ "page_id": id("Page"), "markdown": text("Text to add at the end") }), &["page_id", "markdown"]),
        refs: &[need("page_id", Kind::Page)],
        allowed: Some(f!(can_append)),
        publishes: Some(Publishes { when: f!(is_public), propose: f!(propose_append), answer: TEXT_PROPOSED }),
        run: f!(append_to_page),
    },
    Tool {
        name: "add_image_to_page",
        title: "Add an image to a page",
        description: "Add an image (PNG, JPEG, GIF or WebP, 10 MB at most) to a page, at the end or after the block that holds `after_text`. For a file, leave image_base64 out: the answer gives a one-time `upload_url` to send it to, and how. Give image_base64 only for a very small image. Refused on a page with a public link.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "page_id": id("Page"), "description": text("What the image shows, for people who cannot see it"), "after_text": text("Exact text of the page, found once: the image goes just after its block (default: end of the page)"), "image_base64": text("The image itself, in base64") }), &["page_id", "description"]),
        refs: &[need("page_id", Kind::Page)],
        allowed: Some(f!(can_add_image)),
        publishes: None,
        run: f!(images::add),
    },
    Tool {
        name: "edit_page",
        title: "Correct a passage of a page",
        description: "Replace one passage of a page, given exactly as read_page returns it; an empty new_text removes it. The passage must appear only once: add a few words around it if needed. The rest of the page is untouched, and the previous version is kept in its history. If the page has a public link, the change is only proposed: the person sees it in Looty and accepts or refuses.",
        level: Level::Write,
        writes_page: true,
        schema: || object(json!({ "page_id": id("Page"), "old_text": text("Passage to replace, exactly as in read_page"), "new_text": text("What replaces it; empty to remove the passage") }), &["page_id", "old_text", "new_text"]),
        refs: &[need("page_id", Kind::Page)],
        allowed: Some(f!(can_edit_passage)),
        publishes: Some(Publishes { when: f!(is_public), propose: f!(propose_edit), answer: TEXT_PROPOSED }),
        run: f!(edit_page),
    },
    Tool {
        name: "rewrite_page",
        title: "Rewrite a page",
        description: "Replace the whole text of a page. Prefer edit_page for a correction. Refused when the page holds images, embeds, boards or comments, which would be lost. The previous version is kept in its history. If the page has a public link, the new text is only proposed: the person reads it in Looty and accepts or refuses.",
        level: Level::Write,
        writes_page: true,
        schema: || object(json!({ "page_id": id("Page"), "markdown": text("The whole new text") }), &["page_id", "markdown"]),
        refs: &[need("page_id", Kind::Page)],
        allowed: Some(f!(can_rewrite)),
        publishes: Some(Publishes { when: f!(is_public), propose: f!(propose_rewrite), answer: TEXT_PROPOSED }),
        run: f!(rewrite_page),
    },
    Tool {
        name: "rename_page",
        title: "Rename a page",
        description: "Change the title of a page. Refused when the page has a public link: visitors see the title at once.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "page_id": id("Page"), "title": text("New title, without Markdown") }), &["page_id", "title"]),
        refs: &[need("page_id", Kind::Page)],
        allowed: Some(f!(can_rename)),
        publishes: None,
        run: f!(rename_page),
    },
    Tool {
        name: "trash_page",
        title: "Move a page to the trash",
        description: "Move a page to the trash, with the pages under it. The person can restore it in Looty; nothing is deleted for good from here. Only do this when they asked for this page to be deleted.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "page_id": id("Page") }), &["page_id"]),
        refs: &[need("page_id", Kind::Page)],
        allowed: Some(f!(can_trash)),
        publishes: None,
        run: f!(trash_page),
    },
    Tool {
        name: "create_project",
        title: "Create a project",
        description: "Create a page that carries a project: a Python notebook, a LaTeX document, a Typst document or a small website. It starts almost empty; then use write_notebook for a notebook, or write_project_file for the others (main.tex, main.typ, index.html). Under a portal, it becomes one of the portal's own pages.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "workspace_id": id("Workspace"), "kind": { "type": "string", "enum": ["notebook", "latex", "typst", "website"] }, "title": text("Title"), "inside_item_id": id("Put it at the end of this item of a portal, a section for example; it becomes one of the portal's own pages. Instead of parent_page_id"), "parent_page_id": id("Create it under this page") }), &["workspace_id", "kind", "title"]),
        refs: &[need("workspace_id", Kind::Workspace), maybe("parent_page_id", Kind::Page), maybe("inside_item_id", Kind::PortalItem)],
        allowed: Some(f!(can_create_page)),
        publishes: None,
        run: f!(files::create),
    },
    Tool {
        name: "write_project_file",
        title: "Write a project file",
        description: "Create a text file in a project, or replace it entirely (LaTeX, Typst, HTML, CSS, JavaScript, Python, CSV…). Missing folders are created. The file it replaces is kept for 30 days. For a notebook use write_notebook. Refused when the project is visible outside Looty (published website, page with a public link).",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "project_id": id("Project"), "path": text("Path in the project, like chapters/intro.tex"), "content": text("Whole content of the file") }), &["project_id", "path", "content"]),
        refs: &[need("project_id", Kind::Project)],
        allowed: Some(f!(can_write_project)),
        publishes: None,
        run: f!(files::write),
    },
    Tool {
        name: "write_notebook",
        title: "Write a notebook",
        description: "Write all the cells of a notebook, creating it if needed. Code runs later, when a person opens the notebook and runs it; it is Python in the browser (numpy, pandas, matplotlib… load by themselves). A code cell left as it was keeps its outputs. The previous version is kept for 30 days.",
        level: Level::Write,
        writes_page: false,
        schema: || {
            object(
                json!({
                    "project_id": id("Project"), "path": text("Path of the notebook (default: notebook.ipynb)"),
                    "cells": { "type": "array", "description": "Every cell, in order", "items": object(json!({ "type": { "type": "string", "enum": ["code", "text"], "description": "text: Markdown with LaTeX formulas" }, "source": text("Content of the cell") }), &["type", "source"]) }
                }),
                &["project_id", "cells"],
            )
        },
        refs: &[need("project_id", Kind::Project)],
        allowed: Some(f!(can_write_project)),
        publishes: None,
        run: f!(files::write_notebook),
    },
    Tool {
        name: "edit_project_file",
        title: "Correct a project file",
        description: "Replace one passage of a text file of a project, or of one cell of a notebook, given exactly as read_project_file returns it. The passage must appear only once in the file. The previous version is kept for 30 days.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "project_id": id("Project"), "path": text("Path of the file"), "old_text": text("Passage to replace"), "new_text": text("What replaces it; empty to remove the passage") }), &["project_id", "path", "old_text", "new_text"]),
        refs: &[need("project_id", Kind::Project)],
        allowed: Some(f!(can_write_project)),
        publishes: None,
        run: f!(files::edit),
    },
    Tool {
        name: "remove_project_file",
        title: "Remove a project file",
        description: "Remove a text file from a project. It is kept for 30 days and the person can restore it. Folders and uploaded files (images, PDF…) can only be removed in Looty.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "project_id": id("Project"), "path": text("Path of the file") }), &["project_id", "path"]),
        refs: &[need("project_id", Kind::Project)],
        allowed: Some(f!(can_write_project)),
        publishes: None,
        run: f!(files::remove),
    },
    Tool {
        name: "compile_latex",
        title: "Compile a LaTeX or Typst project",
        description: "Compile a LaTeX or Typst project and refresh its PDF, the one a portal shows. Returns the errors if it fails.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "project_id": id("LaTeX or Typst project") }), &["project_id"]),
        refs: &[need("project_id", Kind::Project)],
        allowed: Some(f!(can_write_project)),
        publishes: None,
        run: f!(files::compile),
    },
    Tool {
        name: "create_task",
        title: "Create a task",
        description: "Create a task in a column of a board (see list_boards for the column ids).",
        level: Level::Write,
        writes_page: false,
        schema: || {
            let mut p = task_properties();
            p["column_id"] = id("Column that receives the task");
            p["assign_to_me"] = json!({ "type": "boolean", "description": "Assign the task to the person who owns this token" });
            object(p, &["column_id", "title"])
        },
        refs: &[need("column_id", Kind::Column)],
        allowed: Some(f!(can_edit_tasks)),
        publishes: None,
        run: f!(create_task),
    },
    Tool {
        name: "update_task",
        title: "Change a task",
        description: "Change a task. Fields left out stay as they are; null clears a date or the description. A task linked to a GitHub issue is refused.",
        level: Level::Write,
        writes_page: false,
        schema: || {
            let mut p = task_properties();
            for k in ["description", "start_date", "due_date"] {
                p[k]["type"] = json!(["string", "null"]);
            }
            p["task_id"] = id("Task");
            p["completed"] = json!({ "type": "boolean", "description": "true: done, false: reopen" });
            object(p, &["task_id"])
        },
        refs: &[need("task_id", Kind::Task)],
        allowed: Some(f!(can_change_task)),
        publishes: None,
        run: f!(update_task),
    },
    Tool {
        name: "move_task",
        title: "Move a task",
        description: "Move a task to another column, of the same board or of another board of the same workspace. The \"done\" column of a board completes the task. A task linked to a GitHub issue is refused.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "task_id": id("Task"), "column_id": id("Destination column"), "position": { "type": "string", "enum": ["top", "bottom"], "description": "Place in the column (default: bottom)" } }), &["task_id", "column_id"]),
        refs: &[need("task_id", Kind::Task), need("column_id", Kind::Column)],
        allowed: Some(f!(can_change_task)),
        publishes: None,
        run: f!(move_task),
    },
    Tool {
        name: "create_event",
        title: "Create an event",
        description: "Create an event in the calendar of a workspace. For whole days, give days alone (2027-01-15) in start and end; the end day is included.",
        level: Level::Write,
        writes_page: false,
        schema: || {
            object(
                json!({
                    "workspace_id": id("Workspace"), "title": text("Title"), "start": text(DATE), "end": text(DATE),
                    "location": text("Place"), "description": text("Plain text"),
                    "timezone": text("IANA time zone of a repeated event (default: the person's)"),
                    "repeat": object(json!({
                        "freq": { "type": "string", "enum": ["daily", "weekly", "monthly", "yearly"] },
                        "interval": { "type": "integer", "minimum": 1, "maximum": 365, "description": "Every N periods (default 1)" },
                        "until": text("Last day, included (2027-06-30)")
                    }), &["freq"])
                }),
                &["workspace_id", "title", "start", "end"],
            )
        },
        refs: &[need("workspace_id", Kind::Workspace)],
        allowed: Some(f!(can_edit_calendar)),
        publishes: None,
        run: f!(create_event),
    },
    Tool {
        name: "list_trainings",
        title: "List trainings",
        description: "List the trainings of a workspace: quizzes, question sets, flashcards and summaries.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "workspace_id": id("Workspace") }), &["workspace_id"]),
        refs: &[need("workspace_id", Kind::Workspace)],
        allowed: None,
        publishes: None,
        run: f!(authoring::list_trainings),
    },
    Tool {
        name: "create_training",
        title: "Create a training",
        description: "Create a training in a workspace, which its members can then use: qcm (questions with choices), questionnaire (also typed answers), flashcards or summary (cards). Only from material the person gave or asked for; right answers must be right, so check them. link_training_to_portal then offers it to the visitors of a portal.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "workspace_id": id("Workspace"), "parent_page_id": id("Put it under this page"), "title": text("Title"), "kind": { "type": "string", "enum": crate::study::KINDS }, "items": authoring::items_schema() }), &["workspace_id", "title", "kind", "items"]),
        refs: &[need("workspace_id", Kind::Workspace), maybe("parent_page_id", Kind::Page)],
        allowed: Some(f!(authoring::check_training)),
        publishes: None,
        run: f!(authoring::create_training),
    },
    Tool {
        name: "read_portal",
        title: "Read a portal",
        description: "Read how a portal is arranged: its sections, its own pages and the pages linked from the workspace, in order, with whether it is online. For a large portal, give `item_id` to read one branch, or `compact` for a short line per item. Visitors only see the last published version, never this draft.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "portal_id": id("Portal (its page id, see list_pages)"), "item_id": id("Only this item and what is inside it"), "compact": { "type": "boolean", "description": "Only item_id, kind, title and inside_item_id of each item (and hidden or on_home when false), for a large portal" } }), &["portal_id"]),
        refs: &[need("portal_id", Kind::Portal), maybe("item_id", Kind::PortalItem)],
        allowed: None,
        publishes: None,
        run: f!(read_portal),
    },
    Tool {
        name: "create_portal",
        title: "Create a portal",
        description: "Create an empty portal: a small website that gathers pages of a workspace for outside visitors. It stays offline. Then write its own pages with create_page (parent_page_id: the portal), and arrange it with add_portal_section, link_page_to_portal and arrange_portal_item.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "workspace_id": id("Workspace"), "title": text("Title"), "parent_page_id": id("Create it under this page") }), &["workspace_id", "title"]),
        refs: &[need("workspace_id", Kind::Workspace), maybe("parent_page_id", Kind::Page)],
        allowed: Some(f!(can_create_page)),
        publishes: None,
        run: f!(create_portal),
    },
    Tool {
        name: "add_portal_section",
        title: "Add a section to a portal",
        description: "Add a section title to a portal, to group its pages. Nothing changes online.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "portal_id": id("Portal"), "title": text("Name of the section"), "inside_item_id": id("Put it at the end of this item (default: end of the portal)") }), &["portal_id", "title"]),
        refs: &[need("portal_id", Kind::Portal), maybe("inside_item_id", Kind::PortalItem)],
        allowed: Some(f!(can_compose_portal)),
        publishes: None,
        run: f!(add_portal_section),
    },
    Tool {
        name: "link_page_to_portal",
        title: "Link a page to a portal",
        description: "Show an existing page of the portal's own workspace in it (only the person can link one from another workspace, in Looty): a text page, a presentation, or the page of a LaTeX or Typst project, or of a notebook. The page stays where it is, and the person must be able to edit it. Nothing changes online.",
        level: Level::Write,
        writes_page: false,
        schema: || {
            object(
                json!({
                    "portal_id": id("Portal"), "page_id": id("Page to show"),
                    "title": text("Title in the portal (default: the page's)"),
                    "inside_item_id": id("Put it at the end of this item (default: end of the portal)"),
                    "with_subpages": { "type": "boolean", "description": "Also show the pages under it, now and later (default false)" }
                }),
                &["portal_id", "page_id"],
            )
        },
        refs: &[need("portal_id", Kind::Portal), need("page_id", Kind::Page), maybe("inside_item_id", Kind::PortalItem)],
        allowed: Some(f!(can_compose_portal)),
        publishes: None,
        run: f!(link_page_to_portal),
    },
    Tool {
        name: "arrange_portal_item",
        title: "Arrange a portal item",
        description: "Move, rename or hide an item of a portal, or keep it off the tiles home (item ids come from read_portal). Give at most one of inside_item_id, before_item_id and after_item_id. To arrange more items in the same call, add them in `moves`, applied in order after item_id; the answer then lists each item touched. Nothing changes online.",
        level: Level::Write,
        writes_page: false,
        schema: || {
            object(
                json!({
                    "portal_id": id("Portal"), "item_id": id("Item to change"),
                    "title": text("Title in the portal; empty: the page's own title"),
                    "hidden": { "type": "boolean", "description": "true: left out of the next publication, with everything inside it" },
                    "with_subpages": { "type": "boolean", "description": "Also show the pages under a linked page" },
                    "on_home": { "type": "boolean", "description": "false: not shown on the tiles home, with everything inside it; still in the menu (default true)" },
                    "inside_item_id": id("Put it at the end of this item"),
                    "before_item_id": id("Put it just before this item"),
                    "after_item_id": id("Put it just after this item"),
                    "moves": {
                        "type": "array", "maxItems": MAX_MOVES, "description": "More items to arrange after item_id, in this order",
                        "items": object(json!({
                            "item_id": id("Item to change"), "title": text("Title in the portal; empty: the page's own title"), "hidden": { "type": "boolean" }, "with_subpages": { "type": "boolean" }, "on_home": { "type": "boolean" },
                            "inside_item_id": id("Put it at the end of this item"), "before_item_id": id("Put it just before this item"), "after_item_id": id("Put it just after this item")
                        }), &["item_id"])
                    }
                }),
                &["portal_id", "item_id"],
            )
        },
        refs: &[need("portal_id", Kind::Portal), need("item_id", Kind::PortalItem), maybe("inside_item_id", Kind::PortalItem), maybe("before_item_id", Kind::PortalItem), maybe("after_item_id", Kind::PortalItem)],
        allowed: Some(f!(can_compose_portal)),
        publishes: None,
        run: f!(arrange_portal_item),
    },
    Tool {
        name: "link_training_to_portal",
        title: "Link a training to a portal",
        description: "Show a training in a portal. Visitors use it without an account, and their answers stay in their browser. Nothing changes online.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "portal_id": id("Portal"), "training_id": id("Training, see list_trainings"), "title": text("Title in the portal (default: its own)"), "inside_item_id": id("Put it at the end of this item (default: end of the portal)") }), &["portal_id", "training_id"]),
        refs: &[need("portal_id", Kind::Portal), need("training_id", Kind::Training), maybe("inside_item_id", Kind::PortalItem)],
        allowed: Some(f!(can_compose_portal)),
        publishes: None,
        run: f!(authoring::link_training),
    },
    Tool {
        name: "unlink_portal_item",
        title: "Take an item out of a portal",
        description: "Take a section, or a page or training linked from the workspace, out of a portal. The document itself is not touched, and what the item held moves up one level. Nothing changes online.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "portal_id": id("Portal"), "item_id": id("Item to take out") }), &["portal_id", "item_id"]),
        refs: &[need("portal_id", Kind::Portal), need("item_id", Kind::PortalItem)],
        allowed: Some(f!(can_compose_portal)),
        publishes: None,
        run: f!(authoring::unlink_item),
    },
    Tool {
        name: "set_portal_look",
        title: "Set the look of a portal",
        description: "Choose the home page (and what its tiles show), the menu, the theme, the colour and the footer of a portal. Only what is given changes. Nothing changes online.",
        level: Level::Write,
        writes_page: false,
        schema: || object(json!({ "portal_id": id("Portal"), "theme": { "type": "string", "enum": crate::theme::THEMES }, "accent": { "type": "string", "enum": crate::theme::ACCENTS, "description": "theme: the theme's own colour" }, "menu": { "type": "string", "enum": ["left", "top"], "description": "left: a tree; top: the sections in a bar" }, "home": { "type": "string", "enum": ["first", "tiles"], "description": "first: the first document; tiles: one tile per section" }, "tiles": { "type": "string", "enum": ["flat", "tree"], "description": "What a tile shows: flat: the top documents of its section, sub-sections as headings; tree: the same, and sub-sections and documents holding others unfold" }, "home_page_id": id("Or this page of the portal as home"), "footer": text("Text at the bottom of every page, 500 characters at most") }), &["portal_id"]),
        refs: &[need("portal_id", Kind::Portal), maybe("home_page_id", Kind::Page)],
        allowed: Some(f!(can_compose_portal)),
        publishes: None,
        run: f!(authoring::set_look),
    },
    Tool {
        name: "preview_portal",
        title: "Preview a portal",
        description: "See what the next publication of a portal would show: each document with its status (new, changed, unchanged, kept, left_out), why one is left out, what is removed from it (boards, links to missing documents…), and what prevents publishing. `preview_url` opens the visual preview, for the person only.",
        level: Level::Read,
        writes_page: false,
        schema: || object(json!({ "portal_id": id("Portal") }), &["portal_id"]),
        refs: &[need("portal_id", Kind::Portal)],
        allowed: None,
        publishes: None,
        run: f!(authoring::preview),
    },
    Tool {
        name: "propose_portal_publication",
        title: "Ask to publish a portal",
        description: "Ask the person to put the current content of a portal online. Nothing is published by this call: it returns a link where they see what visitors will read, and decide. Who can open the portal, its password and its address are only set in Looty.",
        level: Level::Publish,
        writes_page: false,
        schema: || object(json!({ "portal_id": id("Portal") }), &["portal_id"]),
        refs: &[need("portal_id", Kind::Portal)],
        allowed: Some(f!(can_publish_portal)),
        publishes: Some(Publishes { when: f!(always), propose: f!(propose_portal), answer: PORTAL_PROPOSED }),
        run: f!(never_directly),
    },
];

const PRIORITIES: [&str; 5] = ["none", "urgent", "high", "medium", "low"];

fn task_properties() -> Value {
    json!({
        "title": text("Title"),
        "description": text("Description in Markdown: paragraphs, ## headings, lists, task lists, links, code"),
        "priority": { "type": "string", "enum": PRIORITIES },
        "start_date": text(DATE),
        "due_date": text(DATE)
    })
}

impl Tool {
    /// Ce que le client voit de l'outil.
    pub fn definition(&self) -> Definition {
        let Value::Object(schema) = (self.schema)() else { unreachable!("a tool schema is an object") };
        let mut description = self.description.to_string();
        if self.writes_page {
            description.push_str(&format!(" {} See page_writing_guide for the details.", ai_pages::SYNTAX_SUMMARY));
        }
        if self.level == Level::Write {
            description.push_str(" Needs the person's agreement: without it, nothing is written and a link to give them is returned.");
        }
        let hints = ToolAnnotations::with_title(self.title).read_only(self.level == Level::Read).destructive(!self.name.starts_with("create_") && !matches!(self.name, "append_to_page" | "add_image_to_page" | "move_task" | "add_portal_section" | "link_page_to_portal" | "link_training_to_portal" | "set_portal_look" | "unlink_portal_item" | "compile_latex") && self.level == Level::Write).open_world(false);
        Definition::new(self.name, description, schema).with_annotations(hints)
    }
}

impl Call<'_> {
    pub(super) fn pool(&self) -> &PgPool {
        &self.state.pool
    }
    /// Identifiant résolu d'un argument déclaré dans `refs`.
    pub(super) fn id(&self, arg: &str) -> Option<Uuid> {
        self.places.iter().find(|p| p.arg == arg).map(|p| p.id)
    }
    /// Tous ceux d'un argument qui est une liste.
    pub(super) fn ids(&self, arg: &str) -> Vec<Uuid> {
        self.places.iter().filter(|p| p.arg == arg).map(|p| p.id).collect()
    }
    pub(super) fn need_id(&self, arg: &str) -> ApiResult<Uuid> {
        self.id(arg).ok_or_else(|| ApiError::Internal(format!("{arg} is not a declared reference")))
    }
    /// Espace de l'appel : celui de sa première référence.
    pub(super) fn workspace(&self) -> ApiResult<Uuid> {
        self.places.first().map(|p| p.workspace).ok_or_else(|| ApiError::Internal("no reference".into()))
    }
    pub(super) fn str(&self, arg: &str) -> ApiResult<Option<&str>> {
        match self.args.get(arg) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s)),
            Some(_) => Err(ApiError::bad_request(format!("{arg} must be a string"))),
        }
    }
    fn bool(&self, arg: &str) -> ApiResult<Option<bool>> {
        match self.args.get(arg) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_bool().map(Some).ok_or_else(|| ApiError::bad_request(format!("{arg} must be true or false"))),
        }
    }
    pub(super) fn need_str(&self, arg: &str) -> ApiResult<&str> {
        self.str(arg)?.map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| ApiError::bad_request(format!("{arg} is required")))
    }
    fn markdown(&self) -> ApiResult<&str> {
        let md = self.str("markdown")?.filter(|s| !s.trim().is_empty()).ok_or_else(|| ApiError::bad_request("markdown is required"))?;
        if md.len() > MAX_MARKDOWN {
            return Err(ApiError::bad_request(format!("markdown is too long: at most {MAX_MARKDOWN} bytes per call, send it in several calls")));
        }
        Ok(md)
    }
    pub(super) fn url(&self, path: String) -> String {
        format!("{}{path}", self.state.base_url.trim_end_matches('/'))
    }
}

/// Clé d'un résultat qui porte une image (`{ mime, data }`, base64) : elle part à part du texte.
pub(super) const IMAGE: &str = "$image";

pub struct Reply {
    pub text: String,
    /// (type, base64)
    pub image: Option<(String, String)>,
}

impl From<Value> for Reply {
    fn from(mut v: Value) -> Reply {
        let image = v.as_object_mut().and_then(|o| o.remove(IMAGE)).and_then(|i| Some((i["mime"].as_str()?.to_string(), i["data"].as_str()?.to_string())));
        Reply { text: if let Value::String(s) = v { s } else { v.to_string() }, image }
    }
}

/// Exécute un outil. `Err` : texte d'un refus, que le modèle doit lire (ce n'est pas une erreur du protocole).
pub async fn call(state: &AppState, client: &Client, name: &str, args: Value) -> Result<Reply, String> {
    let Some(tool) = TOOLS.iter().find(|t| t.name == name) else {
        return Err(format!("Unknown tool {name}."));
    };
    let args = match args {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    match run(state, client, tool, &args).await {
        Ok(Outcome::Done(v)) => Ok(v.into()),
        Ok(Outcome::NeedsAgreement(a)) => Err(format!(
            "Nothing was written. {}The person has to agree before this client can write in the workspace \"{}\". Give them this link: {}\nThey sign in to Looty, choose how long the agreement lasts (24 hours at most) and accept. Wait until they tell you it is done, then call this tool again with the same arguments.",
            match a.ended {
                Some((at, true)) => format!("The person stopped the previous agreement at {} UTC. ", at.format("%Y-%m-%d %H:%M")),
                Some((at, false)) => format!("The previous agreement ended at {} UTC, the end of the time the person chose. ", at.format("%Y-%m-%d %H:%M")),
                None => String::new(),
            },
            a.workspace,
            a.url
        )),
        Ok(Outcome::Proposed(answer)) => Ok(Value::String(answer).into()),
        Err(e) => Err(explain(e)),
    }
}

enum Outcome {
    Done(Value),
    NeedsAgreement(agreements::Asked),
    /// Réponse complète, lien compris.
    Proposed(String),
}

/// LE contrôle commun à tous les outils : portée du jeton, droits de la personne, accord.
async fn run(state: &AppState, client: &Client, tool: &Tool, args: &Map<String, Value>) -> ApiResult<Outcome> {
    let schema = (tool.schema)();
    if let Some(unknown) = args.keys().find(|k| schema["properties"].get(k.as_str()).is_none()) {
        return Err(ApiError::bad_request(format!("unknown argument {unknown}")));
    }
    let mut call = Call { state, client, args, places: Vec::new() };
    for r in tool.refs {
        let raw: Vec<&str> = match args.get(r.arg) {
            Some(Value::Array(list)) if r.max > 1 => {
                if list.len() > r.max {
                    return Err(ApiError::bad_request(format!("{}: at most {} per call", r.arg, r.max)));
                }
                list.iter().map(|v| v.as_str().ok_or_else(|| ApiError::bad_request(format!("{} must be a list of UUIDs", r.arg)))).collect::<ApiResult<_>>()?
            }
            Some(v) if r.max > 1 && !v.is_null() => return Err(ApiError::bad_request(format!("{} must be a list of UUIDs", r.arg))),
            v => {
                call.str(r.arg)?;
                v.and_then(Value::as_str).into_iter().collect()
            }
        };
        if raw.is_empty() && r.required {
            return Err(ApiError::bad_request(format!("{} is required", r.arg)));
        }
        for raw in raw {
            let id = Uuid::parse_str(raw.trim()).map_err(|_| ApiError::bad_request(format!("{} must be a UUID", r.arg)))?;
            let workspace = within_reach(&state.pool, client, r.kind, id).await?;
            call.places.push(Place { arg: r.arg, id, workspace });
        }
    }
    let several = || call.places.iter().any(|p| Some(p.workspace) != call.places.first().map(|p| p.workspace));
    if tool.level == Level::Read {
        if several() {
            return Err(ApiError::bad_request("everything in one call must be in the same workspace"));
        }
        return Ok(Outcome::Done((tool.run)(&call).await?));
    }
    // Un accord vaut pour un espace : un appel n'en touche jamais deux.
    let workspace = call.workspace()?;
    if several() {
        return Err(ApiError::bad_request("everything in one call must be in the same workspace"));
    }
    let allowed = tool.allowed.ok_or_else(|| ApiError::Internal(format!("{}: no rights check", tool.name)))?;
    allowed(&call).await?;
    let outside = match &tool.publishes {
        _ if tool.level == Level::Publish => true,
        Some(p) => (p.when)(&call).await?,
        None => false,
    };
    if !outside {
        if let Some(asked) = agreements::require(state, client, workspace).await? {
            return Ok(Outcome::NeedsAgreement(asked));
        }
        match (tool.run)(&call).await {
            // Un lien public a été créé entre-temps : la transaction qui écrit l'a vu et n'a rien écrit.
            Err(ApiError::Conflict(m)) if m == ai_tools::PAGE_IS_PUBLIC && tool.publishes.is_some() => {}
            done => return Ok(Outcome::Done(done?)),
        }
    }
    let publishes = tool.publishes.as_ref().ok_or_else(|| ApiError::Internal(format!("{}: cannot propose", tool.name)))?;
    let id = (publishes.propose)(&call).await?;
    Ok(Outcome::Proposed(publishes.answer.replace("{url}", &agreements::publication_url(state, id))))
}

/// Espace d'un élément si le jeton y a accès, sinon `NotFound` : un identifiant deviné ne dit pas s'il existe.
pub(super) async fn within_reach(pool: &PgPool, client: &Client, kind: Kind, id: Uuid) -> ApiResult<Uuid> {
    let sql = match kind {
        Kind::Workspace => "SELECT id, NULL::uuid FROM workspaces WHERE id = $1",
        Kind::Page => "SELECT workspace_id, private_to FROM pages WHERE id = $1",
        Kind::Board => "SELECT workspace_id, private_to FROM boards WHERE id = $1",
        Kind::Column => "SELECT b.workspace_id, b.private_to FROM board_columns c JOIN boards b ON b.id = c.board_id WHERE c.id = $1",
        Kind::Task => "SELECT b.workspace_id, COALESCE(t.private_to, b.private_to) FROM tasks t JOIN board_columns c ON c.id = t.column_id JOIN boards b ON b.id = c.board_id WHERE t.id = $1",
        // L'événement du calendrier d'un tableau personnel l'est aussi.
        Kind::Event => "SELECT e.workspace_id, b.private_to FROM workspace_events e LEFT JOIN looty_calendars c ON c.id = e.calendar_id LEFT JOIN boards b ON b.id = c.board_id WHERE e.id = $1",
        Kind::Project => "SELECT p.workspace_id, COALESCE(p.private_to, pg.private_to) FROM projects p LEFT JOIN pages_all pg ON pg.project_id = p.id WHERE p.id = $1 AND pg.deleted_at IS NULL",
        Kind::Portal => "SELECT p.workspace_id, p.private_to FROM portals r JOIN pages p ON p.id = r.page_id WHERE r.page_id = $1",
        Kind::Training => "SELECT workspace_id, private_to FROM study_sets WHERE id = $1 AND deleted_at IS NULL",
        Kind::PortalItem => "SELECT p.workspace_id, p.private_to FROM portal_nodes n JOIN pages p ON p.id = n.portal_id WHERE n.id = $1",
    };
    let row: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(sql).bind(id).fetch_optional(pool).await?;
    let (workspace, owner) = row.ok_or(ApiError::NotFound)?;
    let personal_ok = owner.is_none_or(|o| o == client.user.id && client.sees_personal(workspace));
    if !client.spaces.contains(&workspace) || !personal_ok {
        return Err(ApiError::NotFound);
    }
    Ok(workspace)
}

/// Ce que le modèle lit d'un refus : jamais un détail interne.
fn explain(e: ApiError) -> String {
    match e {
        ApiError::Unauthorized | ApiError::UnauthorizedReason(_) | ApiError::DemoUnavailable | ApiError::Forbidden => "Refused: the person does not have the right to do this in Looty.".into(),
        ApiError::NotFound => "Not found: it does not exist, or this token has no access to it.".into(),
        ApiError::BadRequest(m) | ApiError::Conflict(m) => match m.as_str() {
            "github_linked" => "Refused: this task is linked to a GitHub issue. Changing or moving it would rename or close the issue in the person's name, so it can only be done in Looty.".into(),
            "use_toggle_validation" => "Refused: each person completes their own part of this task, in Looty.".into(),
            "page_is_a_presentation" => "Refused: this page is a presentation. Its slides can be read here, not changed.".into(),
            "page_is_a_portal" => "Refused: this page is a portal, it has no text of its own. Create a page under it instead (create_page with parent_page_id), or see read_portal.".into(),
            "passage_not_found" => "Not changed: old_text is not in it. Read it again and copy the passage exactly, Markdown included.".into(),
            m if m.starts_with("page_not_convertible") => "Refused: this old page was never opened in the current editor and holds more than text, so writing to it would lose something. Ask the person to open it once in Looty (that converts it), then try again.".into(),
            m if m.starts_with("passage_found_") => "Not changed: old_text appears several times. Add a few words before or after it so that it appears only once.".into(),
            "passage_not_text" => "Refused: this passage holds something Markdown cannot carry (an image, an embed, a board, a colour or a comment), which would be lost. Correct another passage, or let the person do it in Looty.".into(),
            "page_has_more_than_text" => "Refused: this page holds more than text (images, embeds, boards, colours or comments), which would be lost. Use edit_page on the passages to change.".into(),
            "page_is_public" => "Refused: this page has a public link, so visitors would see the change at once. The person can do it in Looty.".into(),
            "project_is_public" => "Refused: this project is visible outside Looty (published website, or page with a public link), so each change would go public at once. The person can change it in Looty, or stop sharing it first.".into(),
            "trash_is_off" => "Refused: this workspace has no trash, so the page would be deleted for good. The person can do it in Looty.".into(),
            "pages_out_of_reach" => "Refused: some pages under this one are out of this token's reach. The person can do it in Looty.".into(),
            "no_such_file" => "Not found: this project has no such file (see read_project).".into(),
            "file_not_text" => "Refused: this is not a text file. Images, PDF and other uploads are managed in Looty.".into(),
            "file_only_in_looty" => "Refused: folders and uploaded files can only be removed in Looty.".into(),
            "file_changed_meanwhile" => "Not changed: someone is typing in this file right now. Read it again, then try again.".into(),
            "use_write_notebook" => "Refused: use write_notebook for a notebook.".into(),
            "notebook_unreadable" => "Refused: this notebook cannot be read. The person can check it in Looty.".into(),
            "latex_unavailable" => "Refused: this Looty has no LaTeX compiler.".into(),
            "portal_personal_item" => "Refused: this page is personal, so it cannot be shown in a portal.".into(),
            "portal_unsupported" => "Refused: a portal cannot be shown inside a portal.".into(),
            "portal_already_linked" => "Refused: this page is already in the portal (see read_portal).".into(),
            "invalid_parent" => "Refused: this place does not exist in the portal, is inside the item itself, or is too deep.".into(),
            "portal_other_space" => "Refused: this document comes from another workspace. Only the person can show more of it, in Looty.".into(),
            "portal_nothing_to_publish" => "Nothing to publish: nothing has changed since the last publication.".into(),
            "portal_empty" => "Refused: the portal has nothing to publish yet.".into(),
            "portal_file_kept" => "Refused: this item is a file kept only in the portal, so taking it out would delete it. Hide it instead (arrange_portal_item), or let the person remove it in Looty.".into(),
            "portal_own_page" => "Refused: this page was written for the portal and has no other place. Hide it instead (arrange_portal_item), or move it to the trash with trash_page.".into(),
            "portal_home_not_inside" => "Refused: the home page must be a page of the portal, see read_portal.".into(),
            "portal_personal" => "Refused: this portal is personal. The person has to share it with the workspace in Looty first.".into(),
            "portal_no_password" | "portal_accounts_required" => "Refused: the person first has to choose who can open the portal, in its Access tab in Looty.".into(),
            "portal_quota" => "Refused: the space for the portals of this workspace is full. An administrator of the workspace can raise it in Looty.".into(),
            _ => format!("Refused: {m}"),
        },
        ApiError::Internal(m) => {
            tracing::error!("mcp: {m}");
            "Internal error in Looty.".into()
        }
    }
}

// ---------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------

async fn list_workspaces(c: &Call<'_>) -> ApiResult<Value> {
    let rows: Vec<(Uuid, String, bool, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT w.id, w.name, w.personal_of IS NOT NULL,
                (SELECT max(a.expires_at) FROM mcp_agreements a WHERE a.token_id = $3 AND a.workspace_id = w.id AND a.status = 'active' AND a.expires_at > NOW())
         FROM workspaces w WHERE w.id = ANY($1)
           AND EXISTS (SELECT 1 FROM workspace_members m WHERE m.workspace_id = w.id AND m.user_id = $2) ORDER BY w.name",
    )
    .bind(&c.client.spaces)
    .bind(c.client.user.id.to_string())
    .bind(c.client.token)
    .fetch_all(c.pool())
    .await?;
    let mut out = Vec::new();
    for (id, name, personal, until) in rows {
        let Some((_, p)) = member_perms(c.pool(), c.client.user.id, id).await? else { continue };
        out.push(json!({
            "workspace_id": id, "name": name, "personal_space": personal, "url": c.url(format!("/w/{id}")),
            "person_can_edit": { "pages": p.docs >= level::EDIT, "tasks": p.boards >= level::EDIT, "events": p.calendar >= level::EDIT },
            "write_agreement_until": until,
        }));
    }
    Ok(json!({ "workspaces": out }))
}

async fn search(c: &Call<'_>) -> ApiResult<Value> {
    let query = c.need_str("query")?;
    let spaces = match c.id("workspace_id") {
        Some(w) => vec![w],
        None => c.client.spaces.clone(),
    };
    let mut out = Vec::new();
    for ws in spaces {
        let found = match crate::workspace::search(c.pool(), &c.client.user, ws, query, c.client.sees_personal(ws)).await {
            Ok(r) => r,
            // La personne a quitté cet espace depuis la création du jeton.
            Err(ApiError::NotFound) => continue,
            Err(e) => return Err(e),
        };
        for r in found.into_iter().filter(|r| matches!(r.r#type.as_str(), "page" | "task" | "board" | "project" | "event")) {
            out.push(json!({ "kind": r.r#type, "id": r.id, "workspace_id": ws, "title": r.title, "snippet": r.snippet, "path": r.path, "date": r.date }));
        }
    }
    Ok(json!({ "results": out }))
}

async fn page_writing_guide(_: &Call<'_>) -> ApiResult<Value> {
    Ok(Value::String(ai_pages::SYNTAX_GUIDE.to_string()))
}

/// Tableaux d'un espace que la personne et le jeton peuvent lire (l'accès aux tableaux est déjà un droit du rôle).
async fn list_boards(c: &Call<'_>) -> ApiResult<Value> {
    let ws = c.workspace()?;
    require_perm(c.pool(), &c.client.user, ws, |p| p.boards >= level::READ).await?;
    let boards: Vec<(Uuid, String, bool, Value)> = sqlx::query_as(
        "SELECT b.id, b.name, b.private_to IS NOT NULL,
                COALESCE((SELECT json_agg(json_build_object('column_id', c.id, 'name', c.name) ORDER BY c.position) FROM board_columns c WHERE c.board_id = b.id), '[]'::json)
         FROM boards b WHERE b.workspace_id = $1 AND (b.private_to IS NULL OR ($3 AND b.private_to = $2)) ORDER BY b.created_at",
    )
    .bind(ws)
    .bind(c.client.user.id)
    .bind(c.client.sees_personal(ws))
    .fetch_all(c.pool())
    .await?;
    let mut out = Vec::new();
    for (id, name, personal, columns) in boards {
        out.push(json!({ "board_id": id, "name": name, "personal": personal, "columns": columns, "done_column_id": crate::board::done_column(c.pool(), id).await?, "url": c.url(format!("/w/{ws}/board/{id}")) }));
    }
    Ok(json!({ "boards": out }))
}

/// Noms des personnes assignées (un identifiant ne dit rien au modèle).
async fn names(pool: &PgPool, ids: &[String]) -> ApiResult<std::collections::HashMap<String, String>> {
    Ok(sqlx::query_as::<_, (String, String)>("SELECT id::text, name FROM users WHERE id::text = ANY($1)").bind(ids).fetch_all(pool).await?.into_iter().collect())
}

fn task_line(t: &crate::board::TaskWithEnrichment, people: &std::collections::HashMap<String, String>) -> Value {
    let mut v = json!({
        "task_id": t.task.id, "title": t.task.title, "completed": t.task.is_completed,
        "priority": PRIORITIES.get(t.task.priority as usize).unwrap_or(&"none"),
    });
    let mut set = |k: &str, x: Value| v[k] = x;
    if let Some(p) = t.task.parent_id {
        set("parent_task_id", json!(p));
    }
    for (k, d) in [("start_date", t.task.start_date), ("due_date", t.task.due_date)] {
        if let Some(d) = d {
            set(k, json!(d));
        }
    }
    if !t.assignees.is_empty() {
        set("assignees", t.assignees.iter().map(|a| people.get(a).cloned().unwrap_or_else(|| "?".into())).collect());
    }
    if !t.labels.is_empty() {
        set("labels", t.labels.iter().map(|l| l.name.clone()).collect());
    }
    if let Some(g) = &t.github {
        set("github_issue", json!(g.url));
    }
    v
}

async fn read_board(c: &Call<'_>) -> ApiResult<Value> {
    let board = c.need_id("board_id")?;
    let ws = c.workspace()?;
    let Json(full) = crate::board::get_board(State(c.pool().clone()), c.client.user, Path(board)).await?;
    let own = c.client.sees_personal(ws);
    let ids: Vec<String> = full.columns.iter().flat_map(|col| &col.tasks).flat_map(|t| t.assignees.clone()).collect();
    let people = names(c.pool(), &ids).await?;
    let done = crate::board::done_column(c.pool(), board).await?;
    let workflow_on = full.extensions.iter().any(|k| k == crate::extensions::WORKFLOW);
    let stale_threshold = if workflow_on { full.stale_days.filter(|&d| d > 0) } else { None };
    let now = chrono::Utc::now();
    let mut left = 1000usize;
    let mut truncated = false;
    let columns: Vec<Value> = full
        .columns
        .iter()
        .map(|col| {
            let is_done = Some(col.column.id) == done;
            let visible_tasks: Vec<_> = col.tasks.iter().filter(|t| own || t.task.private_to.is_none()).collect();
            let top_level_count = visible_tasks.iter().filter(|t| t.task.parent_id.is_none()).count();
            let tasks: Vec<Value> = visible_tasks
                .into_iter()
                .filter(|_| {
                    truncated |= left == 0;
                    let keep = left > 0;
                    left = left.saturating_sub(1);
                    keep
                })
                .map(|t| {
                    let mut v = task_line(t, &people);
                    if workflow_on {
                        v["entered_column_at"] = json!(t.task.entered_column_at);
                        if !t.task.is_completed && !is_done {
                            if let Some(threshold) = stale_threshold {
                                let days = (now - t.task.entered_column_at).num_days();
                                if days >= threshold as i64 {
                                    v["stale_days"] = json!(days);
                                }
                            }
                        }
                    }
                    v
                })
                .collect();
            let mut cobj = json!({ "column_id": col.column.id, "name": col.column.name, "done_column": is_done, "tasks": tasks });
            if workflow_on && !is_done {
                if let Some(limit) = col.column.wip_limit {
                    cobj["wip_limit"] = json!(limit);
                    cobj["limit_exceeded"] = json!(top_level_count > limit as usize);
                }
            }
            cobj
        })
        .collect();
    let mut res = json!({ "board_id": board, "workspace_id": ws, "name": full.name, "url": c.url(format!("/w/{ws}/board/{board}")), "columns": columns, "truncated": truncated });
    if workflow_on {
        res["stale_days"] = json!(full.stale_days);
    }
    Ok(res)
}

async fn describe_task(c: &Call<'_>, task: Uuid) -> ApiResult<Value> {
    let t = crate::board::load_task_enriched(c.pool(), task).await?;
    let ctx = crate::access::task_ctx(c.pool(), task).await?;
    let people = names(c.pool(), &t.assignees).await?;
    let (board, column): (String, String) = sqlx::query_as("SELECT b.name, c.name FROM board_columns c JOIN boards b ON b.id = c.board_id WHERE c.id = $1").bind(ctx.column_id).fetch_one(c.pool()).await?;
    let ws = ctx.workspace_id;
    let mut v = task_line(&t, &people);
    v["workspace_id"] = json!(ws);
    v["board"] = json!({ "board_id": ctx.board_id, "name": board });
    v["column"] = json!({ "column_id": ctx.column_id, "name": column });
    v["url"] = json!(c.url(format!("/w/{ws}/task/{task}")));
    if let Some(d) = t.task.description.as_deref().filter(|d| !d.is_empty()) {
        v["description"] = json!(ai_pages::html_to_markdown(d).chars().take(ai_pages::MAX_READ_CHARS).collect::<String>());
    }
    Ok(v)
}

async fn read_task(c: &Call<'_>) -> ApiResult<Value> {
    let task = c.need_id("task_id")?;
    let ws = c.workspace()?;
    // Droit de lire les tableaux, et tâche personnelle d'autrui introuvable.
    crate::access::task_ctx_for(c.pool(), &c.client.user, task).await?;
    require_perm(c.pool(), &c.client.user, ws, |p| p.boards >= level::READ).await?;
    let mut v = describe_task(c, task).await?;
    let subs: Vec<(Uuid, String, bool)> = sqlx::query_as("SELECT id, title, is_completed FROM tasks WHERE parent_id = $1 AND (private_to IS NULL OR ($3 AND private_to = $2)) ORDER BY position LIMIT 200")
        .bind(task)
        .bind(c.client.user.id)
        .bind(c.client.sees_personal(ws))
        .fetch_all(c.pool())
        .await?;
    v["subtasks"] = subs.into_iter().map(|(id, title, done)| json!({ "task_id": id, "title": title, "completed": done })).collect();
    Ok(v)
}

async fn list_events(c: &Call<'_>) -> ApiResult<Value> {
    let ws = c.workspace()?;
    require_perm(c.pool(), &c.client.user, ws, |p| p.calendar >= level::READ).await?;
    let from = c.str("from")?.map(|s| parse_date("from", s, 0)).transpose()?.unwrap_or_else(Utc::now);
    // Un jour seul en fin de période y est compris.
    let to = c.str("to")?.map(|s| parse_date("to", s, 24)).transpose()?.unwrap_or(from + Duration::days(30));
    if to <= from || to - from > Duration::days(366) {
        return Err(ApiError::bad_request("the period must be between now and 366 days long, with `to` after `from`"));
    }
    // Calendriers des tableaux personnels : ceux d'autrui jamais, ceux de la personne selon le jeton.
    let hidden: Vec<String> = sqlx::query_scalar(
        "SELECT lc.id::text FROM looty_calendars lc JOIN boards b ON b.id = lc.board_id WHERE lc.workspace_id = $1 AND b.private_to IS NOT NULL AND NOT ($3 AND b.private_to = $2)",
    )
    .bind(ws)
    .bind(c.client.user.id)
    .bind(c.client.sees_personal(ws))
    .fetch_all(c.pool())
    .await?;
    let mut all: Vec<Value> = crate::events::occurrences(c.pool(), ws, from, to, false).await?;
    all.retain(|e| !e["calendar_id"].as_str().is_some_and(|x| hidden.iter().any(|h| h == x)));
    all.sort_by_key(|e| e["starts_at"].as_str().map(str::to_string));
    let total = all.len();
    let events: Vec<Value> = all
        .into_iter()
        .take(500)
        .map(|e| json!({ "event_id": e["event_id"], "title": e["summary"], "start": e["starts_at"], "end": e["ends_at"], "all_day": e["all_day"], "location": e["location"], "repeats": e["recurring"] }))
        .collect();
    Ok(json!({ "from": from, "to": to, "total": total, "events": events }))
}

/// Événement ou projet : la même lecture que l'Assistant.
async fn read_item(c: &Call<'_>, kind: &str, id: Uuid) -> ApiResult<Value> {
    let (title, text) = ai_tools::read_item(c.pool(), &c.client.user, kind, id).await?;
    Ok(json!({ "kind": kind, "id": id, "workspace_id": c.workspace()?, "title": title, "content": text }))
}

async fn read_event(c: &Call<'_>) -> ApiResult<Value> {
    read_item(c, "event", c.need_id("event_id")?).await
}

async fn read_project(c: &Call<'_>) -> ApiResult<Value> {
    let project = c.need_id("project_id")?;
    let mut v = read_item(c, "project", project).await?;
    v["files"] = json!(files::list(c.pool(), project).await?);
    Ok(v)
}

async fn list_projects(c: &Call<'_>) -> ApiResult<Value> {
    let ws = c.workspace()?;
    let Json(rows) = crate::projects::list_projects(State(c.state.clone()), c.client.user, Path(ws)).await?;
    let own = c.client.sees_personal(ws);
    // Une page rangée sous une page personnelle l'est devenue, son projet n'en garde pas toujours la marque.
    let private: Vec<Uuid> = sqlx::query_scalar("SELECT project_id FROM pages_all WHERE workspace_id = $1 AND project_id IS NOT NULL AND private_to IS NOT NULL").bind(ws).fetch_all(c.pool()).await?;
    let projects: Vec<Value> = serde_json::to_value(rows)
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| own || (p["personal"] != true && !private.iter().any(|id| p["id"] == json!(id))))
        .map(|p| json!({ "project_id": p["id"], "name": p["name"], "kind": p["kind"], "page_id": p["page_id"], "updated_at": p["updated_at"] }))
        .collect();
    Ok(json!({ "projects": projects }))
}

// ---------------------------------------------------------------------------
// Droits de la personne, avant de demander un accord
// ---------------------------------------------------------------------------

async fn can_create_page(c: &Call<'_>) -> ApiResult<()> {
    let ws = c.workspace()?;
    let user = &c.client.user;
    let (_, perms) = member_perms(c.pool(), user.id, ws).await?.ok_or(ApiError::NotFound)?;
    if let Some(item) = c.id("inside_item_id") {
        if c.id("parent_page_id").is_some() {
            return Err(ApiError::bad_request("give either parent_page_id or inside_item_id"));
        }
        return portals::may_compose(c.state, user, ws, portals::portal_of(c.pool(), item).await?).await;
    }
    let Some(parent) = c.id("parent_page_id") else {
        return if perms.docs >= level::EDIT { Ok(()) } else { Err(ApiError::Forbidden) };
    };
    match require_page_write(c.pool(), user, parent).await {
        Ok(_) if perms.docs >= level::EDIT => return Ok(()),
        Ok(_) | Err(ApiError::Forbidden) => {}
        Err(e) => return Err(e),
    }
    // Sous sa propre page personnelle, ou par un partage « sous-pages permises ».
    let own: bool = sqlx::query_scalar("SELECT private_to IS NOT DISTINCT FROM $2 FROM pages WHERE id = $1").bind(parent).bind(user.id).fetch_one(c.pool()).await?;
    if (own && perms.docs >= level::READ) || crate::access::subpage_grants(c.pool(), user.id, ws).await?.contains(&parent) {
        return Ok(());
    }
    Err(ApiError::Forbidden)
}

/// Page dont la personne peut changer le texte.
async fn can_create_pages(c: &Call<'_>) -> ApiResult<()> {
    can_create_page(c).await?;
    authoring::check_pages(c)
}

async fn can_write_text(c: &Call<'_>) -> ApiResult<()> {
    let page = c.need_id("page_id")?;
    require_page_write(c.pool(), &c.client.user, page).await?;
    // Une présentation n'affiche pas le texte de sa page : l'ajout serait invisible.
    let view: String = sqlx::query_scalar("SELECT default_view FROM pages WHERE id = $1").bind(page).fetch_one(c.pool()).await?;
    match view.as_str() {
        "slides" => Err(ApiError::bad_request("page_is_a_presentation")),
        "portal" => Err(ApiError::bad_request("page_is_a_portal")),
        _ => Ok(()),
    }
}

async fn can_append(c: &Call<'_>) -> ApiResult<()> {
    can_write_text(c).await?;
    c.markdown().map(|_| ())
}

/// Le passage à corriger et son remplacement.
fn passage<'a>(c: &'a Call<'_>) -> ApiResult<(&'a str, &'a str)> {
    let old = c.str("old_text")?.filter(|s| !s.trim().is_empty()).ok_or_else(|| ApiError::bad_request("old_text is required"))?;
    let new = c.str("new_text")?.ok_or_else(|| ApiError::bad_request("new_text is required"))?;
    if new.len() > MAX_MARKDOWN {
        return Err(ApiError::bad_request(format!("new_text is too long: at most {MAX_MARKDOWN} bytes")));
    }
    Ok((old, new))
}

async fn can_edit_passage(c: &Call<'_>) -> ApiResult<()> {
    can_write_text(c).await?;
    let (old, new) = passage(c)?;
    ai_tools::check_change(c.pool(), c.need_id("page_id")?, Change::Passage { old, new }).await
}

async fn can_rewrite(c: &Call<'_>) -> ApiResult<()> {
    can_write_text(c).await?;
    ai_tools::check_change(c.pool(), c.need_id("page_id")?, Change::Text(Op::Replace, c.markdown()?)).await
}

async fn can_rename(c: &Call<'_>) -> ApiResult<()> {
    require_page_write(c.pool(), &c.client.user, c.need_id("page_id")?).await?;
    c.need_str("title")?;
    if is_public(c).await? { Err(ApiError::Conflict(ai_tools::PAGE_IS_PUBLIC.into())) } else { Ok(()) }
}

/// Mettre à la corbeille : jamais une suppression définitive, et jamais une page que le jeton ne voit pas.
async fn can_trash(c: &Call<'_>) -> ApiResult<()> {
    let page = c.need_id("page_id")?;
    let (ws, _) = crate::access::require_page_delete(c.pool(), &c.client.user, page).await?;
    if crate::trash::retention_days(c.pool(), ws).await? == 0 {
        return Err(ApiError::Conflict("trash_is_off".into()));
    }
    let below: Vec<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "WITH RECURSIVE sub AS (SELECT id, private_to FROM pages WHERE id = $1 UNION ALL SELECT p.id, p.private_to FROM pages p JOIN sub ON p.parent_id = sub.id) SELECT id, private_to FROM sub",
    )
    .bind(page)
    .fetch_all(c.pool())
    .await?;
    let role = require_member_or_guest(c.pool(), &c.client.user, ws).await?;
    let visible = visible_pages(c.pool(), &c.client.user, ws, role).await?;
    let own = c.client.sees_personal(ws);
    if below.iter().any(|(id, private)| (private.is_some() && !own) || visible.get(id).is_none_or(|a| *a == PageAccess::None)) {
        return Err(ApiError::Conflict("pages_out_of_reach".into()));
    }
    Ok(())
}

async fn can_write_project(c: &Call<'_>) -> ApiResult<()> {
    files::writable(c.state, &c.client.user, c.need_id("project_id")?).await
}

async fn can_edit_tasks(c: &Call<'_>) -> ApiResult<()> {
    require_perm(c.pool(), &c.client.user, c.workspace()?, |p| p.boards >= level::EDIT).await.map(|_| ())
}

/// Tâche liée à GitHub : la modifier renommerait ou fermerait l'issue au nom de la personne (ADR 0026).
async fn can_change_task(c: &Call<'_>) -> ApiResult<()> {
    can_edit_tasks(c).await?;
    let task = c.need_id("task_id")?;
    crate::access::task_ctx_for(c.pool(), &c.client.user, task).await?;
    if crate::github_sync::issue_of(c.pool(), task).await?.is_some() {
        return Err(ApiError::bad_request("github_linked"));
    }
    Ok(())
}

async fn can_edit_calendar(c: &Call<'_>) -> ApiResult<()> {
    require_perm(c.pool(), &c.client.user, c.workspace()?, |p| p.calendar >= level::EDIT).await.map(|_| ())
}

// ---------------------------------------------------------------------------
// Écriture (par les mêmes fonctions que l'interface : droits revérifiés, activité, temps réel)
// ---------------------------------------------------------------------------

async fn create_page(c: &Call<'_>) -> ApiResult<Value> {
    let ws = c.workspace()?;
    let (state, html) = ai_tools::markdown_to_state(c.markdown()?.to_string()).await?;
    let mut page: crate::page::CreatePage = serde_json::from_value(json!({ "title": c.need_str("title")?, "parent_id": parent_of(c).await? })).map_err(|e| ApiError::Internal(e.to_string()))?;
    page.content = html;
    page.yjs_state = Some(state);
    let (_, Json(page)) = crate::page::create_page(State(c.state.clone()), c.client.user, Path(ws), Json(page)).await?;
    let mut v = json!({ "page_id": page.id, "title": page.title, "url": c.url(format!("/w/{ws}/doc/{}", page.id)) });
    place_in_portal(c, &[page.id], &mut v).await?;
    add_problems(c, ws, c.markdown()?, "", &mut v).await?;
    Ok(v)
}

/// Page sous laquelle créer : celle qui est donnée, ou le portail de l'élément donné.
pub(super) async fn parent_of(c: &Call<'_>) -> ApiResult<Option<Uuid>> {
    match c.id("inside_item_id") {
        Some(item) => Ok(Some(portals::portal_of(c.pool(), item).await?)),
        None => Ok(c.id("parent_page_id")),
    }
}

/// Range des pages neuves dans l'élément demandé du portail, dans l'ordre.
pub(super) async fn place_in_portal(c: &Call<'_>, pages: &[Uuid], v: &mut Value) -> ApiResult<()> {
    let Some(inside) = c.id("inside_item_id") else { return Ok(()) };
    let portal = portals::portal_of(c.pool(), inside).await?;
    let items = portals::place(c.state, &c.client.user, c.workspace()?, portal, pages, inside).await?;
    v["portal_id"] = json!(portal);
    if let [one] = items.as_slice() {
        v["item_id"] = json!(one);
    } else {
        v["item_ids"] = json!(items);
    }
    Ok(())
}

/// Ce qui s'afficherait en erreur dans le texte écrit : le client le corrige sans attendre que la personne le voie.
pub(super) async fn add_problems(c: &Call<'_>, ws: Uuid, md: &str, before: &str, v: &mut Value) -> ApiResult<()> {
    let preamble: String = sqlx::query_scalar("SELECT latex_preamble FROM workspaces WHERE id = $1").bind(ws).fetch_one(c.pool()).await?;
    let (md, before) = (md.to_string(), before.to_string());
    let found = tokio::task::spawn_blocking(move || ai_pages::problems(&md, &before, &preamble)).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    if !found.is_empty() {
        v["problems"] = json!(found);
    }
    Ok(())
}

async fn check_text(c: &Call<'_>) -> ApiResult<Value> {
    let ws = c.workspace()?;
    let before = match c.id("page_id") {
        Some(p) => {
            require_page_read(c.pool(), &c.client.user, p).await?;
            ai_tools::page_markdown(c.pool(), p).await?.1
        }
        None => String::new(),
    };
    let mut v = json!({});
    add_problems(c, ws, c.markdown()?, &before, &mut v).await?;
    if v.get("problems").is_none() {
        v["problems"] = json!([]);
    }
    Ok(v)
}

async fn can_add_image(c: &Call<'_>) -> ApiResult<()> {
    can_write_text(c).await?;
    if is_public(c).await? {
        return Err(ApiError::Conflict(ai_tools::PAGE_IS_PUBLIC.into()));
    }
    images::allowed(c).await
}

async fn is_public(c: &Call<'_>) -> ApiResult<bool> {
    Ok(sqlx::query_scalar("SELECT COALESCE(is_public, FALSE) AND share_token IS NOT NULL FROM pages WHERE id = $1").bind(c.need_id("page_id")?).fetch_one(c.pool()).await?)
}

async fn propose_append(c: &Call<'_>) -> ApiResult<Uuid> {
    agreements::propose(c.state, c.client, c.workspace()?, agreements::PAGE_APPEND, c.need_id("page_id")?, c.markdown()?).await
}

async fn append_to_page(c: &Call<'_>) -> ApiResult<Value> {
    let page = c.need_id("page_id")?;
    change_page(c, page, Change::Text(Op::Append, c.markdown()?)).await
}

async fn change_page(c: &Call<'_>, page: Uuid, change: Change<'_>) -> ApiResult<Value> {
    // Les formules écrites plus haut dans la page y définissent peut-être des macros.
    let written = match change {
        Change::Text(op, md) => Some((md.to_string(), if op == Op::Append { ai_tools::page_markdown(c.pool(), page).await?.1 } else { String::new() })),
        // Un passage n'a de sens que dans sa page : elle est vérifiée entière, avant et après.
        Change::Passage { .. } => Some((String::new(), ai_tools::page_markdown(c.pool(), page).await?.1)),
        Change::Image { .. } => None,
    };
    let passage = matches!(change, Change::Passage { .. });
    ai_tools::change_for_client(c.pool(), &c.client.user, page, change, false).await?;
    crate::page::announce_edit(c.state, page, c.client.user.id).await;
    let mut v = json!({ "page_id": page, "changed": true, "url": c.url(format!("/w/{}/doc/{page}", c.workspace()?)), "note": "The previous version is kept in the page's history." });
    match written {
        Some((_, before)) if passage => {
            let after = ai_tools::page_markdown(c.pool(), page).await?.1;
            let (mut was, mut now) = (json!({}), json!({}));
            add_problems(c, c.workspace()?, &before, "", &mut was).await?;
            add_problems(c, c.workspace()?, &after, "", &mut now).await?;
            // Seuls les défauts que la correction a fait apparaître : le numéro de ligne change, pas le défaut.
            let gist = |p: &Value| p.as_str().map(|s| s.split_once(": ").filter(|(l, _)| l.starts_with("line ")).map_or(s, |(_, r)| r).to_string()).unwrap_or_default();
            let mut old: Vec<String> = was["problems"].as_array().into_iter().flatten().map(gist).collect();
            let fresh: Vec<Value> = now["problems"].as_array().into_iter().flatten().filter(|p| match old.iter().position(|o| *o == gist(p)) {
                Some(i) => {
                    old.remove(i);
                    false
                }
                None => true,
            }).cloned().collect();
            if !fresh.is_empty() {
                v["problems"] = json!(fresh);
            }
        }
        Some((md, before)) => add_problems(c, c.workspace()?, &md, &before, &mut v).await?,
        None => {}
    }
    Ok(v)
}

async fn edit_page(c: &Call<'_>) -> ApiResult<Value> {
    let (old, new) = passage(c)?;
    change_page(c, c.need_id("page_id")?, Change::Passage { old, new }).await
}

async fn propose_edit(c: &Call<'_>) -> ApiResult<Uuid> {
    agreements::propose(c.state, c.client, c.workspace()?, agreements::PAGE_EDIT, c.need_id("page_id")?, &json!(passage(c)?).to_string()).await
}

async fn rewrite_page(c: &Call<'_>) -> ApiResult<Value> {
    change_page(c, c.need_id("page_id")?, Change::Text(Op::Replace, c.markdown()?)).await
}

async fn propose_rewrite(c: &Call<'_>) -> ApiResult<Uuid> {
    agreements::propose(c.state, c.client, c.workspace()?, agreements::PAGE_REPLACE, c.need_id("page_id")?, c.markdown()?).await
}

async fn rename_page(c: &Call<'_>) -> ApiResult<Value> {
    let (ws, page) = (c.workspace()?, c.need_id("page_id")?);
    let change: crate::page::UpdatePage = serde_json::from_value(json!({ "title": c.need_str("title")? })).map_err(|e| ApiError::Internal(e.to_string()))?;
    let Json(p) = crate::page::update_page(State(c.state.clone()), c.client.user, Path((ws, page)), Json(change)).await?;
    Ok(json!({ "page_id": page, "title": p.title }))
}

async fn trash_page(c: &Call<'_>) -> ApiResult<Value> {
    let (ws, page) = (c.workspace()?, c.need_id("page_id")?);
    crate::trash::trash_page(c.state, ws, page, Some(c.client.user.id)).await?;
    Ok(json!({ "page_id": page, "in_trash": true, "note": format!("Kept {} days in the trash; the person can restore it in Looty.", crate::trash::retention_days(c.pool(), ws).await?) }))
}

fn priority(c: &Call<'_>) -> ApiResult<Option<i32>> {
    let Some(p) = c.str("priority")? else { return Ok(None) };
    PRIORITIES.iter().position(|x| *x == p).map(|i| Some(i as i32)).ok_or_else(|| ApiError::bad_request(format!("priority must be one of {}", PRIORITIES.join(", "))))
}

/// Date d'une tâche : un jour seul est enregistré à midi UTC, comme dans l'interface (jour sans heure).
fn parse_date(arg: &str, s: &str, hour: i64) -> ApiResult<DateTime<Utc>> {
    let s = s.trim();
    if let Ok(d) = chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Ok(d.and_time(chrono::NaiveTime::MIN).and_utc() + Duration::hours(hour));
    }
    DateTime::parse_from_rfc3339(s).map(|d| d.with_timezone(&Utc)).map_err(|_| ApiError::bad_request(format!("{arg} must be a {DATE}")))
}

/// Champs communs à la création et à la modification ; un champ `null` reste `null` (il efface).
fn task_fields(c: &Call<'_>) -> ApiResult<Map<String, Value>> {
    let mut out = Map::new();
    if let Some(t) = c.str("title")? {
        out.insert("title".into(), json!(t));
    }
    if let Some(p) = priority(c)? {
        out.insert("priority".into(), json!(p));
    }
    for k in ["start_date", "due_date"] {
        if c.args.get(k).is_some() {
            out.insert(k.into(), json!(c.str(k)?.map(|s| parse_date(k, s, 12)).transpose()?));
        }
    }
    if c.args.get("description").is_some() {
        let md = c.str("description")?.unwrap_or("");
        if md.len() > MAX_MARKDOWN {
            return Err(ApiError::bad_request("description is too long"));
        }
        out.insert("description".into(), json!(description_html(md)?));
    }
    Ok(out)
}

/// HTML d'une description de tâche. Son éditeur est plus simple que celui des pages : ce qu'il ne connaît pas
/// (formules, diagrammes, tableaux, encadrés) devient du code, du texte ou une citation plutôt que d'y disparaître.
fn description_html(md: &str) -> ApiResult<Option<String>> {
    if md.trim().is_empty() {
        return Ok(None);
    }
    fn plain(inlines: Vec<Inline>) -> Vec<Inline> {
        inlines.into_iter().map(|i| if let Inline::Math(m) = i { Inline::Text(format!("${m}$"), vec![]) } else { i }).collect()
    }
    fn simple(blocks: Vec<Block>) -> Vec<Block> {
        blocks
            .into_iter()
            .flat_map(|b| match b {
                Block::Heading(l, t) => vec![Block::Heading(l.clamp(2, 3), plain(t))],
                Block::Para(t) => vec![Block::Para(plain(t))],
                Block::Bullet(i) => vec![Block::Bullet(i.into_iter().map(simple).collect())],
                Block::Ordered(i) => vec![Block::Ordered(i.into_iter().map(simple).collect())],
                Block::Tasks(i) => vec![Block::Tasks(i.into_iter().map(|(d, b)| (d, simple(b))).collect())],
                Block::Quote(b) | Block::Notice(_, b) => vec![Block::Quote(simple(b))],
                Block::Toggle(_, title, b) => std::iter::once(Block::Para(plain(title))).chain(simple(b)).collect(),
                Block::Math(s) | Block::Mermaid(s) | Block::D2(s) | Block::Graph(s) => vec![Block::Code(None, s)],
                Block::Table(rows) => rows
                    .into_iter()
                    .map(|r| {
                        let mut line = Vec::new();
                        for (i, cell) in r.into_iter().enumerate() {
                            if i > 0 {
                                line.push(Inline::Text(" | ".into(), vec![]));
                            }
                            line.extend(plain(cell));
                        }
                        Block::Para(line)
                    })
                    .collect(),
                Block::Code(..) | Block::Rule => vec![b],
            })
            .collect()
    }
    let state = ai_pages::blocks_to_state(&simple(ai_pages::parse_markdown(md)));
    let html = ai_pages::state_to_html(&state).map_err(ApiError::Internal)?;
    Ok(Some(crate::board::sanitize_rich_text(&html)))
}

fn request<T: serde::de::DeserializeOwned>(fields: Map<String, Value>) -> ApiResult<T> {
    serde_json::from_value(Value::Object(fields)).map_err(|e| ApiError::bad_request(e.to_string()))
}

async fn create_task(c: &Call<'_>) -> ApiResult<Value> {
    c.need_str("title")?;
    let mut fields = task_fields(c)?;
    if c.bool("assign_to_me")? == Some(true) {
        fields.insert("assignees".into(), json!([c.client.user.id]));
    }
    let Json(t) = crate::board::create_task(State(c.state.clone()), c.client.user, Path(c.need_id("column_id")?), Json(request(fields)?)).await?;
    describe_task(c, t.task.id).await
}

async fn update_task(c: &Call<'_>) -> ApiResult<Value> {
    let mut fields = task_fields(c)?;
    if let Some(done) = c.bool("completed")? {
        fields.insert("is_completed".into(), json!(done));
    }
    if fields.is_empty() {
        return Err(ApiError::bad_request("nothing to change"));
    }
    let task = c.need_id("task_id")?;
    let _ = crate::board::update_task(State(c.state.clone()), c.client.user, Path(task), Json(request(fields)?)).await?;
    describe_task(c, task).await
}

async fn move_task(c: &Call<'_>) -> ApiResult<Value> {
    let (task, column) = (c.need_id("task_id")?, c.need_id("column_id")?);
    let position: f64 = match c.str("position")? {
        None | Some("bottom") => crate::board::next_task_position(c.pool(), column).await?,
        Some("top") => sqlx::query_scalar("SELECT COALESCE(MIN(position), 131072) / 2 FROM tasks WHERE column_id = $1").bind(column).fetch_one(c.pool()).await?,
        Some(_) => return Err(ApiError::bad_request("position must be top or bottom")),
    };
    let _ = crate::board::move_task(State(c.state.clone()), c.client.user, Path(task), Json(crate::board::MoveTaskReq { column_id: column, position })).await?;
    describe_task(c, task).await
}

async fn create_event(c: &Call<'_>) -> ApiResult<Value> {
    let ws = c.workspace()?;
    let (start, end) = (c.need_str("start")?, c.need_str("end")?);
    let day = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok();
    if day(start) != day(end) {
        return Err(ApiError::bad_request("start and end must both be days, or both have a time"));
    }
    for (k, v) in [("start", start), ("end", end)] {
        parse_date(k, v, 0)?;
    }
    let tz = match c.str("timezone")? {
        Some(z) if z.parse::<chrono_tz::Tz>().is_err() => return Err(ApiError::bad_request("timezone must be an IANA name, like Europe/Paris")),
        Some(z) => Some(z.to_string()),
        None => sqlx::query_scalar::<_, Option<String>>("SELECT timezone FROM users WHERE id = $1").bind(c.client.user.id).fetch_one(c.pool()).await?,
    };
    let fields = json!({
        "title": c.need_str("title")?, "start": start, "end": end, "all_day": day(start), "tz": tz,
        "location": c.str("location")?, "description": c.str("description")?, "repeat": c.args.get("repeat"),
    });
    let Value::Object(fields) = fields else { unreachable!() };
    let Json(made) = crate::events::create(State(c.state.clone()), c.client.user, Path(ws), Json(request(fields)?)).await.map_err(|e| match e {
        ApiError::BadRequest(m) if m == "event_invalid" => ApiError::bad_request("the event is not valid: check that it ends after it starts, lasts less than a year, and that `until` is after the start"),
        e => e,
    })?;
    Ok(json!({ "event_id": made["id"], "url": c.url(format!("/w/{ws}/calendar?event={}", made["id"].as_str().unwrap_or_default())) }))
}

// ---------------------------------------------------------------------------
// Portails (ADR 0028)
// ---------------------------------------------------------------------------

async fn can_compose_portal(c: &Call<'_>) -> ApiResult<()> {
    portals::may_compose(c.state, &c.client.user, c.workspace()?, c.need_id("portal_id")?).await
}

async fn can_publish_portal(c: &Call<'_>) -> ApiResult<()> {
    portals::may_publish(c.state, &c.client.user, c.workspace()?, c.need_id("portal_id")?).await
}

pub(super) async fn describe_portal(c: &Call<'_>, portal: Uuid) -> ApiResult<Value> {
    let ws = c.workspace()?;
    let mut v = portals::read(c.state, &c.client.user, ws, portal, c.client.sees_personal(ws), &c.client.spaces).await?;
    v["url"] = json!(c.url(format!("/w/{ws}/doc/{portal}")));
    Ok(v)
}

/// L'élément touché seulement : rangés un par un, dix documents renverraient dix fois tout le portail.
pub(super) async fn describe_item(c: &Call<'_>, portal: Uuid, item: &Value) -> ApiResult<Value> {
    let p = describe_portal(c, portal).await?;
    let found = p["items"].as_array().into_iter().flatten().find(|i| i["item_id"] == *item).cloned();
    Ok(json!({ "portal_id": portal, "url": p["url"], "item": found, "item_count": p["items"].as_array().map_or(0, Vec::len) }))
}

async fn read_portal(c: &Call<'_>) -> ApiResult<Value> {
    let mut v = describe_portal(c, c.need_id("portal_id")?).await?;
    let mut items = v["items"].as_array().cloned().unwrap_or_default();
    v["item_count"] = json!(items.len());
    // Une branche : l'élément et ce qu'il porte, dans l'ordre du menu.
    if let Some(root) = c.id("item_id") {
        let mut inside = std::collections::HashSet::from([root.to_string()]);
        items.retain(|i| {
            let id = i["item_id"].as_str().unwrap_or("").to_string();
            let keep = inside.contains(&id) || i["inside_item_id"].as_str().is_some_and(|p| inside.contains(p));
            if keep {
                inside.insert(id);
            }
            keep
        });
        // Un élément d'un autre portail n'en est pas une branche.
        if items.is_empty() {
            return Err(ApiError::NotFound);
        }
    }
    if c.bool("compact")? == Some(true) {
        for i in &mut items {
            if let Some(o) = i.as_object_mut() {
                o.retain(|k, _| matches!(k.as_str(), "item_id" | "kind" | "title" | "inside_item_id" | "hidden" | "on_home" | "not_readable"));
                if o.get("hidden") == Some(&json!(false)) {
                    o.remove("hidden");
                }
            }
        }
    }
    v["items"] = json!(items);
    Ok(v)
}

async fn create_portal(c: &Call<'_>) -> ApiResult<Value> {
    let ws = c.workspace()?;
    let page: crate::page::CreatePage = serde_json::from_value(json!({ "title": c.need_str("title")?, "parent_id": c.id("parent_page_id"), "default_view": "portal" })).map_err(|e| ApiError::Internal(e.to_string()))?;
    let (_, Json(page)) = crate::page::create_page(State(c.state.clone()), c.client.user, Path(ws), Json(page)).await?;
    describe_portal(c, page.id).await
}

async fn add_portal_section(c: &Call<'_>) -> ApiResult<Value> {
    let portal = c.need_id("portal_id")?;
    let made = portals::add_section(c.state, &c.client.user, c.workspace()?, portal, c.need_str("title")?, c.id("inside_item_id")).await?;
    describe_item(c, portal, &made["id"]).await
}

async fn link_page_to_portal(c: &Call<'_>) -> ApiResult<Value> {
    let portal = c.need_id("portal_id")?;
    let subpages = c.bool("with_subpages")?.unwrap_or(false);
    let made = portals::link_page(c.state, &c.client.user, c.workspace()?, portal, c.need_id("page_id")?, c.str("title")?, c.id("inside_item_id"), subpages).await?;
    describe_item(c, portal, &made["id"]).await
}

/// Rangements d'un appel au plus, en plus du premier.
const MAX_MOVES: usize = 100;

/// Un rangement : l'élément et ce qui change. Les identifiants de `moves` ne sont pas des références déclarées : chacun
/// est cherché dans ce portail seulement (`portals::arrange`), déjà vérifié pour ce jeton.
fn move_of(m: &Map<String, Value>, item: Uuid) -> ApiResult<(Uuid, portals::Change)> {
    let get_id = |k: &str| -> ApiResult<Option<Uuid>> {
        match m.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_str().and_then(|s| Uuid::parse_str(s.trim()).ok()).map(Some).ok_or_else(|| ApiError::bad_request(format!("{k} must be a UUID"))),
        }
    };
    let flag = |k: &str| -> ApiResult<Option<bool>> {
        match m.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_bool().map(Some).ok_or_else(|| ApiError::bad_request(format!("{k} must be true or false"))),
        }
    };
    let mut spots = [get_id("inside_item_id")?.map(portals::Spot::Inside), get_id("before_item_id")?.map(portals::Spot::Before), get_id("after_item_id")?.map(portals::Spot::After)].into_iter().flatten();
    let spot = spots.next();
    if spots.next().is_some() {
        return Err(ApiError::bad_request("give only one of inside_item_id, before_item_id and after_item_id"));
    }
    let title = match m.get("title") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => return Err(ApiError::bad_request("title must be a string")),
    };
    Ok((item, portals::Change { title, hidden: flag("hidden")?, with_subpages: flag("with_subpages")?, on_home: flag("on_home")?, spot }))
}

async fn arrange_portal_item(c: &Call<'_>) -> ApiResult<Value> {
    let portal = c.need_id("portal_id")?;
    let mut all = vec![move_of(c.args, c.need_id("item_id")?)?];
    let moves = match c.args.get("moves") {
        None | Some(Value::Null) => None,
        Some(Value::Array(l)) if l.len() <= MAX_MOVES => Some(l),
        Some(Value::Array(_)) => return Err(ApiError::bad_request(format!("moves: at most {MAX_MOVES} per call"))),
        Some(_) => return Err(ApiError::bad_request("moves must be a list")),
    };
    for (i, m) in moves.into_iter().flatten().enumerate() {
        let m = m.as_object().ok_or_else(|| ApiError::bad_request("each move is an object"))?;
        if let Some(k) = m.keys().find(|k| !matches!(k.as_str(), "item_id" | "title" | "hidden" | "with_subpages" | "on_home" | "inside_item_id" | "before_item_id" | "after_item_id")) {
            return Err(ApiError::bad_request(format!("moves[{i}]: unknown argument {k}")));
        }
        let item = m.get("item_id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s.trim()).ok()).ok_or_else(|| ApiError::bad_request(format!("moves[{i}]: item_id must be a UUID")))?;
        all.push(move_of(m, item)?);
    }
    let ws = c.workspace()?;
    let mut done = Vec::new();
    for (i, (item, change)) in all.into_iter().enumerate() {
        // Les rangements déjà faits restent : la réponse dit lequel a échoué.
        if let Err(e) = portals::arrange(c.state, &c.client.user, ws, portal, item, change).await {
            if i == 0 {
                return Err(e);
            }
            return Err(ApiError::bad_request(format!("moves[{}] ({item}) not done, the {i} before it are: {}", i - 1, explain(e))));
        }
        done.push(item);
    }
    if moves.is_none() {
        return describe_item(c, portal, &json!(done[0])).await;
    }
    let p = describe_portal(c, portal).await?;
    let list = p["items"].as_array().cloned().unwrap_or_default();
    let items: Vec<Value> = done.iter().filter_map(|d| list.iter().find(|x| x["item_id"] == json!(d)).cloned()).collect();
    Ok(json!({ "portal_id": portal, "url": p["url"], "items": items, "item_count": list.len() }))
}

async fn always(_: &Call<'_>) -> ApiResult<bool> {
    Ok(true)
}

/// Rien à garder que la demande : la personne voit l'aperçu du moment, et son clic publie celui-là.
async fn propose_portal(c: &Call<'_>) -> ApiResult<Uuid> {
    let (ws, portal) = (c.workspace()?, c.need_id("portal_id")?);
    portals::ready(c.state, &c.client.user, ws, portal).await?;
    agreements::propose(c.state, c.client, ws, agreements::PORTAL, portal, "").await
}

/// Un outil de niveau `Publish` ne s'exécute jamais à la demande du client.
async fn never_directly(_: &Call<'_>) -> ApiResult<Value> {
    Err(ApiError::Internal("a publication is never run by a tool".into()))
}

#[cfg(test)]
mod registry_tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_tool_declares_its_references_and_its_checks() {
        let mut seen = HashSet::new();
        for t in TOOLS {
            assert!(seen.insert(t.name), "{} twice", t.name);
            let schema = (t.schema)();
            let props = schema["properties"].as_object().unwrap();
            // Un identifiant oublié dans `refs` contournerait la portée du jeton.
            for key in props.keys().filter(|k| k.ends_with("_id") || k.ends_with("_ids")) {
                assert!(t.refs.iter().any(|r| r.arg == key && (r.max > 1) == key.ends_with("_ids")), "{}: {key} is not a declared reference", t.name);
            }
            let required: Vec<&str> = schema["required"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
            for r in t.refs {
                assert!(props.contains_key(r.arg), "{}: {} is not in the schema", t.name, r.arg);
                assert_eq!(r.required, required.contains(&r.arg), "{}: {}", t.name, r.arg);
            }
            if t.level == Level::Read {
                assert!(t.allowed.is_none() && t.publishes.is_none(), "{} only reads", t.name);
            } else {
                assert!(t.allowed.is_some(), "{}: who may write?", t.name);
                assert!(t.refs.first().is_some_and(|r| r.required), "{}: which workspace?", t.name);
            }
            assert!(t.level != Level::Publish || t.publishes.is_some(), "{} publishes without showing what", t.name);
        }
    }

    #[test]
    fn nothing_deletes_for_good_shares_or_administers() {
        for t in TOOLS {
            for word in ["delete", "purge", "share", "permission", "admin", "mail", "moodle", "drive", "study", "password", "address", "withdraw", "restore", "cut"] {
                assert!(!t.name.contains(word), "{}", t.name);
            }
        }
    }

    #[test]
    fn the_writing_guide_is_the_assistants_and_page_tools_summarise_it() {
        for t in TOOLS.iter().filter(|t| t.writes_page) {
            let d = t.definition().description.unwrap().to_string();
            assert!(d.contains(ai_pages::SYNTAX_SUMMARY) && d.contains("page_writing_guide"), "{}", t.name);
        }
        // Le résumé ne promet rien que le guide ne décrit pas.
        for word in ["mermaid", "looty-graph", "LaTeX", ":::info", "task lists", "$$"] {
            assert!(ai_pages::SYNTAX_SUMMARY.contains(word) && ai_pages::SYNTAX_GUIDE.contains(word), "{word}");
        }
    }

    #[test]
    fn a_task_description_keeps_what_its_editor_cannot_draw() {
        let html = description_html("# Titre\n\n$x^2$ puis\n\n```mermaid\ngraph TD\n```\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n:::info\nnote\n:::\n\n- [ ] faire").unwrap().unwrap();
        for part in ["<h2>Titre</h2>", "$x^2$", "graph TD", "1 | 2", "<blockquote>", "note", "faire"] {
            assert!(html.contains(part), "{part}: {html}");
        }
        assert!(!html.contains("<table") && !html.contains("mermaid"), "{html}");
        assert_eq!(description_html("  ").unwrap(), None);
        assert!(!description_html("[x](javascript:alert(1)) <script>a</script>").unwrap().unwrap().contains("<script"));
    }

    #[test]
    fn dates_are_days_or_instants() {
        assert_eq!(parse_date("d", "2027-01-15", 12).unwrap().to_rfc3339(), "2027-01-15T12:00:00+00:00");
        assert_eq!(parse_date("d", "2027-01-15T14:00:00+01:00", 12).unwrap().to_rfc3339(), "2027-01-15T13:00:00+00:00");
        assert!(parse_date("d", "tomorrow", 12).is_err());
    }
}
