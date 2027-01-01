use std::io::{IsTerminal, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Days, Local, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::api::{Api, Replay};
use crate::config::{self, Config, Instance, Named};
use crate::fail::{Fail, Kind};
use crate::find::{self, Match};
use crate::text::{self, line};
use crate::{program, when, Agenda, Choose, Due, Login, Page, Res, TaskAdd, TaskList};

pub struct Ctx {
    pub instance: Option<String>,
    pub workspace: Option<String>,
    pub json: bool,
    /// A workspace could not be read: the command ends with an error, after showing the others.
    pub partial: AtomicBool,
}

#[derive(Clone, Deserialize)]
struct Space {
    id: String,
    name: String,
    role: String,
}

#[derive(Deserialize)]
struct OpenTask {
    id: String,
    title: String,
    due_date: Option<DateTime<Utc>>,
    priority: i32,
    board_id: String,
    board_name: String,
    column_name: String,
    is_per_person: bool,
    assigned_to_me: bool,
    done_by_me: bool,
    #[serde(default)]
    is_blocked: bool,
    #[serde(default)]
    labels: Vec<Named>,
    /// What the instance sent, for --json.
    #[serde(skip)]
    raw: Value,
    #[serde(skip)]
    space: String,
}

#[derive(Deserialize)]
struct Event {
    id: String,
    summary: Option<String>,
    location: Option<String>,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    all_day: bool,
}

#[derive(Deserialize)]
struct PageRow {
    id: String,
    title: String,
    updated_at: DateTime<Utc>,
}

/// Most rows the instance lists for a workspace.
const TASK_LIMIT: usize = 1000;

/// Asks about several workspaces at the same time; the answers keep their order.
fn each<T: Send>(spaces: &[Space], ask: impl Fn(&Space) -> Res<T> + Sync) -> Vec<Res<T>> {
    let mut all = Vec::with_capacity(spaces.len());
    for some in spaces.chunks(6) {
        std::thread::scope(|scope| {
            let asked: Vec<_> = some.iter().map(|w| scope.spawn(|| ask(w))).collect();
            all.extend(asked.into_iter().map(|a| a.join().unwrap_or_else(|_| Err("internal error".into()))));
        });
    }
    all
}

/// An instance in use, with its entry in the configuration file if it has one.
struct Session {
    api: Api,
    name: Option<String>,
    saved: Instance,
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

fn priority(p: i32) -> &'static str {
    ["", "urgent", "high", "medium", "low"].get(p as usize).copied().unwrap_or("")
}

/// The possible choices, to end an error that asks for one.
fn names<'a>(all: impl Iterator<Item = &'a str>) -> String {
    all.take(10).map(|n| format!("\n  {}", text::clean(n))).collect()
}

fn space_named<'a>(spaces: &'a [Space], wanted: &str) -> Res<&'a Space> {
    find::one(spaces, wanted, Match::Part, "workspace", |w| &w.id, |w| &w.name)
}

fn board_named<'a>(boards: &'a [Named], wanted: &str) -> Res<&'a Named> {
    find::one(boards, wanted, Match::Part, "board", |b| &b.id, |b| &b.name)
}

impl Session {
    fn spaces(&self) -> Res<Vec<Space>> {
        Ok(serde_json::from_value(self.api.get("/api/workspaces")?["workspaces"].take())?)
    }

    fn boards(&self, ws: &str) -> Res<Vec<Named>> {
        Ok(serde_json::from_value(self.api.get(&format!("/api/workspaces/{ws}/boards"))?)?)
    }

    fn open_tasks(&self, space: &Space, all: bool) -> Res<Vec<OpenTask>> {
        let scope = if all { "all" } else { "mine" };
        let mut got = self.api.query(&format!("/api/workspaces/{}/my_tasks", space.id), &[("scope", scope)])?;
        let Value::Array(rows) = got["tasks"].take() else { return Ok(Vec::new()) };
        if rows.len() >= TASK_LIMIT {
            eprintln!(
                "note: {} has more than {TASK_LIMIT} open tasks; only the first ones, by due date, are read",
                text::clean(&space.name)
            );
        }
        rows.into_iter()
            .map(|mut raw| {
                let mut t: OpenTask = serde_json::from_value(raw.clone())?;
                raw["workspace_id"] = json!(space.id);
                t.raw = raw;
                t.space = space.name.clone();
                Ok(t)
            })
            .collect()
    }
}

impl Ctx {
    fn session(&self) -> Res<Session> {
        let (name, saved) = Config::load()?.select(self.instance.as_deref())?;
        Ok(Session {
            api: Api::new(&saved),
            name,
            saved,
        })
    }

    /// The workspace asked for, or every one the person is a member of.
    fn reach(&self, s: &Session) -> Res<Vec<Space>> {
        let mut spaces = s.spaces()?;
        if let Some(w) = &self.workspace {
            return Ok(vec![space_named(&spaces, w)?.clone()]);
        }
        // A guest only sees the pages shared with them.
        spaces.retain(|w| w.role != "guest");
        Ok(spaces)
    }

    /// What was read from each workspace. One that refuses does not hide the others.
    fn readable<T>(&self, spaces: &[Space], got: Vec<Res<T>>) -> Res<Vec<T>> {
        let mut read = Vec::new();
        let mut first = None;
        for (w, r) in spaces.iter().zip(got) {
            match r {
                Ok(x) => read.push(x),
                Err(e) if matches!(e.kind, Kind::Refused | Kind::Other) && spaces.len() > 1 => {
                    eprintln!("warning: {}: {}", text::clean(&w.name), text::clean_lines(&e.message));
                    first.get_or_insert(e);
                }
                Err(e) => return Err(e),
            }
        }
        match first {
            Some(e) if read.is_empty() => return Err(e),
            Some(_) => self.partial.store(true, Ordering::Relaxed),
            None => {}
        }
        Ok(read)
    }

    /// The one workspace a command writes to.
    fn space(&self, s: &Session) -> Res<Space> {
        let spaces = s.spaces()?;
        if let Some(w) = &self.workspace {
            return Ok(space_named(&spaces, w)?.clone());
        }
        if let Some(w) = &s.saved.workspace {
            return spaces.into_iter().find(|x| x.id == w.id).ok_or_else(|| {
                format!(
                    "the default workspace \"{}\" is out of reach; choose another one: {} workspace use NAME",
                    w.name,
                    program()
                )
                .into()
            });
        }
        // A guest cannot create anything there: not a candidate.
        let mine: Vec<&Space> = spaces.iter().filter(|w| w.role != "guest").collect();
        match mine.as_slice() {
            [one] => Ok((*one).clone()),
            [] => Err("this token reaches no workspace".into()),
            _ => Err(format!(
                "which workspace? Add -w NAME, or choose a default one: {} workspace use NAME{}",
                program(),
                names(mine.iter().map(|w| w.name.as_str()))
            )
            .into()),
        }
    }

    fn done(&self, value: Value, message: String) {
        if self.json {
            line(&value.to_string());
        } else {
            line(&text::clean(&message));
        }
    }

    // --- Instances, workspaces, boards ---

    pub fn login(&self, a: Login) -> Res<()> {
        let url = config::check_url(config::instance_of(&a.url), a.allow_http)?;
        Api::new(&Instance::at(&url)).check()?;
        let name = a
            .name
            .unwrap_or_else(|| url.split("://").nth(1).unwrap_or(&url).split('/').next().unwrap_or("").to_string());
        let token = if std::io::stdin().is_terminal() {
            eprintln!("Create a token in {url}: Settings > Security & access > API tokens.");
            rpassword::prompt_password("Token (hidden): ")?
        } else {
            text::input(None)?
        };
        let token = token.trim().to_string();
        if !token.starts_with("looty_") || token.contains(char::is_whitespace) {
            return Err("this is not a Looty access token (it starts with looty_)".into());
        }
        let mut cfg = Config::load()?;
        // Signing in again, for example with a new token, keeps the choices made for this instance.
        let kept = cfg.instances.get(&name).filter(|i| i.url == url).cloned();
        let instance = Instance {
            url: url.clone(),
            token,
            workspace: kept.as_ref().and_then(|k| k.workspace.clone()),
            board: kept.and_then(|k| k.board),
        };
        let me = Api::new(&instance).get("/api/auth/me")?;
        if me["authenticated"] != true {
            return Err("the instance refuses this token".into());
        }
        cfg.instances.insert(name.clone(), instance);
        cfg.default = Some(name.clone());
        cfg.save()?;
        let who = me["user"]["name"].as_str().unwrap_or("?");
        self.done(json!({ "instance": name, "url": url, "user": who }), format!("Signed in to {name} as {who}."));
        if std::io::stderr().is_terminal() {
            eprintln!("Next: {0} task list, {0} agenda, or {0} --help.", program());
        }
        Ok(())
    }

    pub fn logout(&self, name: Option<String>) -> Res<()> {
        let mut cfg = Config::load()?;
        let name = name.or(self.instance.clone()).or(cfg.default.clone()).ok_or("not signed in")?;
        if cfg.instances.remove(&name).is_none() {
            return Err(format!("unknown instance \"{name}\"").into());
        }
        if cfg.default.as_ref() == Some(&name) {
            cfg.default = cfg.instances.keys().next().cloned();
        }
        cfg.save()?;
        self.done(
            json!({ "removed": name }),
            format!("{name} is forgotten here. Its token still works: revoke it in Looty if you no longer need it."),
        );
        Ok(())
    }

    /// A list where `*` marks the default choice.
    fn list(&self, rows: &[Named], chosen: Option<&str>, extra: impl Fn(usize) -> String) {
        if self.json {
            let all: Vec<Value> = rows
                .iter()
                .map(|r| json!({ "id": r.id, "name": r.name, "default": chosen == Some(&r.id) }))
                .collect();
            return line(&json!(all).to_string());
        }
        let rows: Vec<Vec<String>> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| vec![if chosen == Some(&r.id) { "*" } else { "" }.into(), r.name.clone(), extra(i)])
            .collect();
        text::print(&text::table(&rows));
    }

    pub fn instances(&self, c: Choose) -> Res<()> {
        let mut cfg = Config::load()?;
        match c {
            Choose::List => {
                let rows: Vec<Named> = cfg
                    .instances
                    .keys()
                    .map(|k| Named {
                        id: k.clone(),
                        name: k.clone(),
                    })
                    .collect();
                self.list(&rows, cfg.default.as_deref(), |i| cfg.instances[&rows[i].id].url.clone());
            }
            Choose::Use { name } => {
                if !cfg.instances.contains_key(&name) {
                    return Err(format!("unknown instance \"{name}\"").into());
                }
                cfg.default = Some(name.clone());
                cfg.save()?;
                self.done(json!({ "default": name }), format!("Now using {name}."));
            }
        }
        Ok(())
    }

    fn remember(&self, s: &Session, change: impl FnOnce(&mut Instance)) -> Res<()> {
        let name = s.name.as_ref().ok_or("LOOTY_URL is set: nothing to remember; use -w and --board")?;
        let mut cfg = Config::load()?;
        change(cfg.instances.get_mut(name).ok_or("this instance was just removed")?);
        cfg.save()
    }

    pub fn workspaces(&self, c: Choose) -> Res<()> {
        let s = self.session()?;
        let spaces = s.spaces()?;
        match c {
            Choose::List => {
                let rows: Vec<Named> = spaces
                    .iter()
                    .map(|w| Named {
                        id: w.id.clone(),
                        name: w.name.clone(),
                    })
                    .collect();
                self.list(&rows, s.saved.workspace.as_ref().map(|w| w.id.as_str()), |i| spaces[i].role.clone());
            }
            Choose::Use { name } => {
                let w = space_named(&spaces, &name)?;
                let chosen = Named {
                    id: w.id.clone(),
                    name: w.name.clone(),
                };
                self.remember(&s, |i| {
                    if i.workspace.as_ref().map(|x| &x.id) != Some(&chosen.id) {
                        i.board = None;
                    }
                    i.workspace = Some(chosen.clone());
                })?;
                self.done(json!(chosen), format!("Default workspace: {}.", chosen.name));
            }
        }
        Ok(())
    }

    pub fn boards(&self, c: Choose) -> Res<()> {
        let s = self.session()?;
        let space = self.space(&s)?;
        let boards = s.boards(&space.id)?;
        match c {
            Choose::List => self.list(&boards, s.saved.board.as_ref().map(|b| b.id.as_str()), |_| String::new()),
            Choose::Use { name } => {
                let b = board_named(&boards, &name)?.clone();
                self.remember(&s, |i| {
                    i.workspace = Some(Named {
                        id: space.id.clone(),
                        name: space.name.clone(),
                    });
                    i.board = Some(b.clone());
                })?;
                self.done(json!(b), format!("New tasks go to {} ({}).", b.name, space.name));
            }
        }
        Ok(())
    }

    // --- Tasks ---

    pub fn task_add(&self, a: TaskAdd) -> Res<()> {
        let due = a.due.as_deref().map(|d| when::due(d, today())).transpose()?;
        let description = match a.description.as_deref() {
            Some("-") => Some(text::input(None)?),
            other => other.map(str::to_string),
        };
        let s = self.session()?;
        let space = self.space(&s)?;
        let boards = s.boards(&space.id)?;
        let board = match (&a.board, &s.saved.board) {
            (Some(b), _) => board_named(&boards, b)?,
            (None, Some(d)) if boards.iter().any(|b| b.id == d.id) => board_named(&boards, &d.id)?,
            _ => match boards.as_slice() {
                [one] => one,
                [] => return Err(format!("no board in {}; create one in Looty first", space.name).into()),
                _ => {
                    return Err(format!(
                        "which board? Add --board NAME, or choose a default one: {} board use NAME{}",
                        program(),
                        names(boards.iter().map(|b| b.name.as_str()))
                    )
                    .into())
                }
            },
        };
        let mut full = s.api.get(&format!("/api/boards/{}", board.id))?;
        let columns: Vec<Named> = serde_json::from_value(full["columns"].take())?;
        let column = match &a.column {
            Some(c) => find::one(&columns, c, Match::Part, "column", |c| &c.id, |c| &c.name)?,
            None => columns.first().ok_or_else(|| format!("the board \"{}\" has no column", board.name))?,
        };
        let mut body = Map::new();
        body.insert("id".into(), json!(Uuid::new_v4().to_string()));
        body.insert("title".into(), json!(a.title.join(" ")));
        if !a.labels.is_empty() {
            let known: Vec<Named> = serde_json::from_value(full["labels"].take())?;
            let ids = a
                .labels
                .iter()
                .map(|l| find::one(&known, l, Match::Exact, "label", |l| &l.id, |l| &l.name).map(|l| l.id.clone()))
                .collect::<Res<Vec<String>>>()?;
            body.insert("labels".into(), json!(ids));
        }
        if let Some(d) = due {
            body.insert("due_date".into(), json!(d));
        }
        if let Some(p) = a.priority {
            body.insert("priority".into(), json!(p as i32));
        }
        if let Some(d) = description.map(|d| text::paragraphs(&d)).filter(|d| !d.is_empty()) {
            body.insert("description".into(), json!(d));
        }
        if !a.unassigned {
            let me = s.api.get("/api/auth/me")?;
            body.insert("assignees".into(), json!([me["user"]["id"]]));
        }
        let task = s.api.create(&format!("/api/boards/columns/{}/tasks", column.id), &Value::Object(body))?;
        let id = task["id"].as_str().unwrap_or("");
        let message = format!("{}  {}  ({} / {})", short(id), task["title"].as_str().unwrap_or(""), board.name, column.name);
        self.done(task.clone(), message);
        Ok(())
    }

    pub fn task_list(&self, a: TaskList) -> Res<()> {
        let s = self.session()?;
        let spaces = self.reach(&s)?;
        let got = each(&spaces, |w| s.open_tasks(w, a.all));
        let mut tasks: Vec<OpenTask> = self.readable(&spaces, got)?.into_iter().flatten().collect();
        if let Some(wanted) = &a.board {
            let mut boards: Vec<Named> = tasks
                .iter()
                .map(|t| Named {
                    id: t.board_id.clone(),
                    name: t.board_name.clone(),
                })
                .collect();
            boards.sort_by(|x, y| x.id.cmp(&y.id));
            boards.dedup_by(|x, y| x.id == y.id);
            let id = board_named(&boards, wanted)
                .map_err(|e| format!("{e} (among the boards with open tasks)"))?
                .id
                .clone();
            tasks.retain(|t| t.board_id == id);
        }
        let low = |s: &String| s.to_lowercase();
        let (search, label) = (a.search.as_ref().map(low), a.label.as_ref().map(low));
        let now = today();
        tasks.retain(|t| {
            let day = t.due_date.as_ref().map(when::due_day);
            search.as_ref().is_none_or(|q| t.title.to_lowercase().contains(q))
                && label.as_ref().is_none_or(|l| t.labels.iter().any(|x| x.name.to_lowercase() == *l))
                && a.due.is_none_or(|d| in_period(d, day, now))
        });
        sort(&mut tasks);
        if self.json {
            line(&json!(tasks.iter().map(|t| &t.raw).collect::<Vec<_>>()).to_string());
            return Ok(());
        }
        if tasks.is_empty() {
            eprintln!("No open task.");
            return Ok(());
        }
        let several = spaces.len() > 1;
        let rows: Vec<Vec<String>> = tasks
            .iter()
            .map(|t| {
                let due = t.due_date.as_ref().map(when::show_due).unwrap_or_default();
                let place = format!("{} / {}", t.board_name, t.column_name);
                vec![
                    short(&t.id).into(),
                    due,
                    priority(t.priority).into(),
                    t.title.clone(),
                    place,
                    if several { t.space.clone() } else { String::new() },
                ]
            })
            .collect();
        text::print(&text::table(&rows));
        Ok(())
    }

    pub fn task_done(&self, wanted: &[String], force: bool) -> Res<()> {
        let s = self.session()?;
        let mut open = Vec::new();
        let spaces = self.reach(&s)?;
        // All of them or nothing: a title must be known to be the only one.
        for tasks in each(&spaces, |w| s.open_tasks(w, true)) {
            open.extend(tasks?);
        }
        // Everything is found before anything is changed: a mistyped title does not leave half the work done.
        let mut todo: Vec<&OpenTask> = Vec::new();
        let mut finished: Vec<String> = Vec::new();
        for w in wanted {
            match find::one(&open, w, Match::Exact, "open task", |t| &t.id, |t| &t.title) {
                Ok(t) if t.done_by_me => finished.push(t.id.clone()),
                Ok(t) if t.is_per_person && !t.assigned_to_me => {
                    return Err(format!("\"{}\": each assigned person completes their own part, and you are not one of them", t.title).into())
                }
                Ok(t) if t.is_blocked && !force => {
                    return Err(format!("\"{}\" still waits for another task; add --force to complete it anyway", t.title).into())
                }
                Ok(t) if todo.iter().any(|x| x.id == t.id) => {}
                Ok(t) => todo.push(t),
                Err(e) => match Uuid::parse_str(w).ok().map(|id| s.api.get(&format!("/api/boards/tasks/{id}"))) {
                    Some(Ok(t)) if t["is_completed"] == true => finished.push(w.clone()),
                    _ => return Err(e),
                },
            }
        }
        let mut out: Vec<Value> = finished.iter().map(|id| json!({ "id": id, "is_completed": true, "changed": false })).collect();
        if !self.json {
            for id in &finished {
                line(&format!("{}  already done", short(id)));
            }
        }
        let mut failed = None;
        for t in todo {
            let complete = match self.complete(&s, &spaces, t) {
                Ok(c) => c,
                Err(e) => {
                    failed = Some(e.told(|m| format!("\"{}\": {m}", t.title)));
                    break;
                }
            };
            out.push(json!({ "id": t.id, "is_completed": complete, "changed": true }));
            if !self.json {
                let note = if complete { "" } else { "  (your part; others still have theirs to do)" };
                line(&text::clean(&format!("{}  done: {}{note}", short(&t.id), t.title)));
            }
        }
        if self.json {
            line(&json!(out).to_string());
        }
        failed.map_or(Ok(()), Err)
    }

    /// Completes an open task and says whether it is complete for everyone. The instance only knows how to toggle, so
    /// without an answer the task is read again before anything is sent a second time.
    fn complete(&self, s: &Session, spaces: &[Space], t: &OpenTask) -> Res<bool> {
        let path = format!("/api/boards/tasks/{}/toggle_validation", t.id);
        let toggle = || s.api.put(&path, None, Replay::Once).map(|after| after["is_completed"] == true);
        match toggle() {
            Err(e) if e.unsure => {
                let space = spaces.iter().find(|w| t.raw["workspace_id"] == w.id.as_str()).ok_or("unknown workspace")?;
                match s.open_tasks(space, true)?.iter().find(|x| x.id == t.id) {
                    Some(x) if !x.done_by_me => toggle(),
                    now => Ok(now.is_none()),
                }
            }
            done => done,
        }
    }

    // --- Agenda ---

    pub fn agenda(&self, a: Agenda) -> Res<()> {
        let first = when::day(&a.day, today())?;
        let last = first.checked_add_days(Days::new(u64::from(a.days) - 1)).ok_or("this period is too far away")?;
        let after = last.succ_opt().ok_or("this period is too far away")?;
        let (from, to) = (when::midnight(first).to_rfc3339(), when::midnight(after).to_rfc3339());
        let s = self.session()?;
        let mut events: Vec<(Event, Value)> = Vec::new();
        let mut tasks = Vec::new();
        let spaces = self.reach(&s)?;
        let got = each(&spaces, |w| {
            let path = format!("/api/workspaces/{}/calendars/events", w.id);
            Ok((s.api.query(&path, &[("from", &from), ("to", &to)])?, s.open_tasks(w, false)?))
        });
        for (mut got, due) in self.readable(&spaces, got)? {
            if let Value::Array(rows) = got["events"].take() {
                for raw in rows {
                    let e: Event = serde_json::from_value(raw.clone())?;
                    let (start, end) = days_of(&e);
                    // Personal calendars come with every workspace.
                    if start <= last && end >= first && !events.iter().any(|(x, _)| x.id == e.id) {
                        events.push((e, raw));
                    }
                }
            }
            tasks.extend(due);
        }
        let now = today();
        tasks.retain(|t| {
            t.due_date
                .as_ref()
                .map(when::due_day)
                .is_some_and(|d| d <= last && (d >= first || (d < now && first == now)))
        });
        events.sort_by(|(a, _), (b, _)| (!a.all_day, a.starts_at, &a.id).cmp(&(!b.all_day, b.starts_at, &b.id)));
        sort(&mut tasks);
        if self.json {
            let events: Vec<&Value> = events.iter().map(|(_, raw)| raw).collect();
            let tasks: Vec<&Value> = tasks.iter().map(|t| &t.raw).collect();
            line(&json!({ "from": first, "to": last, "events": events, "tasks": tasks }).to_string());
            return Ok(());
        }
        let mut blocks: Vec<String> = Vec::new();
        let late: Vec<Vec<String>> = tasks
            .iter()
            .filter(|t| t.due_date.as_ref().map(when::due_day).is_some_and(|d| d < first))
            .map(|t| task_row(t, true))
            .collect();
        if !late.is_empty() {
            blocks.push(format!("Overdue\n{}", text::table(&late)));
        }
        for day in first.iter_days().take_while(|d| *d <= last) {
            let mut rows: Vec<Vec<String>> = events
                .iter()
                .filter(|(e, _)| {
                    let (x, y) = days_of(e);
                    x <= day && day <= y
                })
                .map(|(e, _)| event_row(e, day))
                .collect();
            rows.extend(
                tasks
                    .iter()
                    .filter(|t| t.due_date.as_ref().map(when::due_day) == Some(day))
                    .map(|t| task_row(t, false)),
            );
            if !rows.is_empty() {
                blocks.push(format!("{}\n{}", day.format("%A %Y-%m-%d"), text::table(&rows)));
            }
        }
        if blocks.is_empty() {
            eprintln!("Nothing planned.");
        } else {
            text::print(&blocks.join("\n"));
        }
        Ok(())
    }

    // --- Pages ---

    pub fn page(&self, p: Page) -> Res<()> {
        match p {
            Page::List { search } => {
                let s = self.session()?;
                let mut raw = s.api.get(&format!("/api/workspaces/{}/pages", self.space(&s)?.id))?;
                let low = search.map(|q| q.to_lowercase());
                if let (Value::Array(rows), Some(q)) = (&mut raw, &low) {
                    rows.retain(|r| r["title"].as_str().unwrap_or("").to_lowercase().contains(q));
                }
                if self.json {
                    line(&raw.to_string());
                    return Ok(());
                }
                let mut pages: Vec<PageRow> = serde_json::from_value(raw)?;
                pages.sort_by_key(|p| std::cmp::Reverse(p.updated_at));
                let rows: Vec<Vec<String>> = pages
                    .iter()
                    .map(|p| {
                        vec![
                            short(&p.id).into(),
                            p.updated_at.with_timezone(&Local).format("%Y-%m-%d").to_string(),
                            p.title.clone(),
                        ]
                    })
                    .collect();
                text::print(&text::table(&rows));
            }
            Page::Get { page, output } => {
                let s = self.session()?;
                let id = self.page_id(&s, &page, Match::Part)?;
                let got = s.api.get(&format!("/api/pages/{id}/markdown"))?;
                let markdown = got["markdown"].as_str().unwrap_or("");
                let omitted: Vec<&str> = got["omitted"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                if !omitted.is_empty() {
                    eprintln!("note: Markdown cannot carry everything in this page: {}", text::clean(&omitted.join(", ")));
                }
                let whole = if self.json {
                    format!("{got}\n")
                } else {
                    format!("{}\n", markdown.trim_end_matches('\n'))
                };
                match output.filter(|o| o != "-") {
                    Some(file) => std::fs::write(&file, whole).map_err(|e| format!("cannot write {file}: {e}"))?,
                    None if std::io::stdout().is_terminal() => text::print(&text::clean_lines(&whole)),
                    None => text::print(&whole),
                }
            }
            Page::Push {
                page,
                file,
                append,
                allow_empty,
            } => {
                let markdown = text::input(file.as_deref())?;
                // `failing-command | looty page push` sends nothing: it must not erase the page.
                if markdown.trim().is_empty() && !(allow_empty && !append) {
                    return Err("nothing to write: the text is empty (--allow-empty erases the page)".into());
                }
                let mode = if append { "append" } else { "replace" };
                let sent = self.session().and_then(|s| {
                    let id = self.page_id(&s, &page, Match::Exact)?;
                    self.write(&s, &id, &markdown, mode, None)
                });
                sent.map_err(|e| keep(e, file.as_deref(), &markdown))?;
            }
            Page::New { title, file, parent, personal } => {
                let markdown = match &file {
                    None if std::io::stdin().is_terminal() => String::new(),
                    f => text::input(f.as_deref())?,
                };
                self.create_page(title, parent, personal, &markdown)
                    .map_err(|e| keep(e, file.as_deref(), &markdown))?;
            }
            Page::Edit { page } => self.edit(&page)?,
        }
        std::io::stdout().flush().ok();
        Ok(())
    }

    fn create_page(&self, title: String, parent: Option<String>, personal: bool, markdown: &str) -> Res<()> {
        let s = self.session()?;
        let ws = self.space(&s)?.id;
        let mut body = json!({ "id": Uuid::new_v4().to_string(), "title": title, "personal": personal });
        if let Some(p) = parent {
            body["parent_id"] = json!(self.page_id(&s, &p, Match::Exact)?);
        }
        let made = s.api.create(&format!("/api/workspaces/{ws}/pages"), &body)?;
        let id = made["id"].as_str().ok_or("unexpected answer from the instance")?;
        if markdown.trim().is_empty() {
            self.done(json!({ "id": id, "workspace_id": ws }), format!("{}/w/{ws}/doc/{id}", s.saved.url));
        } else {
            self.write(&s, id, markdown, "replace", None)
                .map_err(|e| e.told(|m| format!("the page {id} was created, but its text was not written: {m}")))?;
        }
        Ok(())
    }

    /// Opens the text of a page in an editor, and writes it back if nobody changed the page in the meantime.
    fn edit(&self, page: &str) -> Res<()> {
        let s = self.session()?;
        let id = self.page_id(&s, page, Match::Exact)?;
        let got = s.api.get(&format!("/api/pages/{id}/markdown"))?;
        let before = got["markdown"].as_str().ok_or("unexpected answer from the instance")?;
        if got["can_edit"] == false {
            return Err("you can read this page, not change it".into());
        }
        if got["omitted"].as_array().is_some_and(|o| !o.is_empty()) {
            return Err("this page holds more than Markdown can carry; edit it in Looty".into());
        }
        let file = std::env::temp_dir().join(format!("looty-{}.md", Uuid::new_v4().simple()));
        let text = format!("{}\n", before.trim_end_matches('\n'));
        config::write_private(&file, text.as_bytes()).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
        let kept = |e: Fail| e.told(|m| format!("{m}\nYour text is kept in {}", file.display()));
        let opened = std::time::Instant::now();
        let after = open_editor(&file).and_then(|()| text::input(file.to_str())).map_err(kept)?;
        if after == text {
            let _ = std::fs::remove_file(&file);
            eprintln!("Nothing changed.");
            if opened.elapsed().as_secs() < 2 {
                eprintln!("If your editor opens its own window, make it wait: for example EDITOR=\"code --wait\".");
            }
            return Ok(());
        }
        if after.trim().is_empty() {
            return Err(kept("the text is empty: nothing was written".into()));
        }
        self.write(&s, &id, &after, "replace", Some(before)).map_err(kept)?;
        let _ = std::fs::remove_file(&file);
        Ok(())
    }

    // --- Status ---

    pub fn status(&self) -> Res<()> {
        let s = self.session()?;
        let start = std::time::Instant::now();
        let health = s.api.get("/api/health")?;
        let took = start.elapsed().as_millis();
        let version = health["version"].as_str().unwrap_or("?");
        let me = s.api.get("/api/auth/me")?;
        let user = me["user"]["name"].as_str().unwrap_or("?");
        let spaces = s.spaces()?;
        // No page has this id: only the way the instance says so matters.
        let markdown = !matches!(s.api.get(&format!("/api/pages/{}/markdown", Uuid::nil())), Err(e) if e.kind == Kind::Outdated);
        let file = if s.name.is_some() {
            config::path()?.display().to_string()
        } else {
            "none (LOOTY_URL)".into()
        };
        if self.json {
            line(
                &json!({ "url": s.saved.url, "instance": s.name, "version": version, "user": user, "workspaces": spaces.len(),
                "workspace": s.saved.workspace, "board": s.saved.board, "page_markdown": markdown, "cli_version": env!("CARGO_PKG_VERSION") })
                .to_string(),
            );
            return Ok(());
        }
        let chosen = |n: &Option<Named>| n.as_ref().map_or("none chosen".to_string(), |n| n.name.clone());
        let pages = if markdown { "yes" } else { "no: the instance needs an update" };
        let rows = [
            ("Instance", format!("{} (Looty {version}, {took} ms)", s.saved.url)),
            ("Signed in as", user.to_string()),
            ("Workspaces", format!("{} (default: {})", spaces.len(), chosen(&s.saved.workspace))),
            ("Board", chosen(&s.saved.board)),
            ("Markdown pages", pages.to_string()),
            ("Settings", file),
            ("This program", env!("CARGO_PKG_VERSION").to_string()),
        ];
        text::print(&text::table(&rows.map(|(k, v)| vec![k.to_string(), v])));
        Ok(())
    }

    fn write(&self, s: &Session, id: &str, markdown: &str, mode: &str, expected: Option<&str>) -> Res<()> {
        let mut body = json!({ "markdown": markdown, "mode": mode });
        if let Some(e) = expected {
            body["expected"] = json!(e);
        }
        // Sent twice, a whole text is the same text; an addition would be there twice, and a comparison would see its own change.
        let replay = if mode == "replace" && expected.is_none() {
            Replay::Safe
        } else {
            Replay::Once
        };
        let got = s
            .api
            .put(&format!("/api/pages/{id}/markdown"), Some(&body), replay)
            .map_err(|e| match e.unsure {
                true => e.told(|m| format!("{m}\nThe text may have been added all the same: look at the page before sending it again")),
                false => e,
            })?;
        let address = format!("{}/w/{}/doc/{id}", s.saved.url, got["workspace_id"].as_str().unwrap_or(""));
        self.done(got, address);
        Ok(())
    }

    fn page_id(&self, s: &Session, wanted: &str, how: Match) -> Res<String> {
        if let Some(path) = wanted.strip_prefix("https://").or(wanted.strip_prefix("http://")) {
            let here = s.saved.url.split_once("://").map_or("", |(_, h)| h);
            let id = path
                .strip_prefix(here)
                .filter(|p| p.starts_with('/'))
                .and_then(|p| p.split(['/', '?', '#']).rev().find_map(|x| Uuid::parse_str(x).ok()));
            return id
                .map(|i| i.to_string())
                .ok_or_else(|| format!("this is not the address of a page of {}", s.saved.url).into());
        }
        if let Ok(id) = Uuid::parse_str(wanted) {
            return Ok(id.to_string());
        }
        let spaces = match &self.workspace {
            Some(_) => vec![self.space(s)?],
            None => s.spaces()?,
        };
        let mut pages: Vec<PageRow> = Vec::new();
        let list = |w: &Space| Ok(serde_json::from_value::<Vec<PageRow>>(s.api.get(&format!("/api/workspaces/{}/pages", w.id))?)?);
        for some in each(&spaces, list) {
            pages.extend(some?);
        }
        Ok(find::one(&pages, wanted, how, "page", |p| &p.id, |p| &p.title)?.id.clone())
    }
}

/// Text that came through a pipe is nowhere else: a failure must not lose it. One file, always the last text.
fn keep(e: Fail, file: Option<&str>, markdown: &str) -> Fail {
    if file.is_some_and(|f| f != "-") || markdown.trim().is_empty() {
        return e;
    }
    let Ok(path) = config::path().map(|p| p.with_file_name("unsent.md")) else {
        return e;
    };
    match config::write_private(&path, markdown.as_bytes()) {
        Ok(()) => e.told(|m| format!("{m}\nThe text is kept in {}", path.display())),
        Err(_) => e,
    }
}

/// The editor may come with options (`code --wait`): the system's shell reads the line, as for git.
fn open_editor(file: &Path) -> Res<()> {
    let set = ["VISUAL", "EDITOR"].iter().find_map(|v| std::env::var(v).ok().filter(|e| !e.trim().is_empty()));
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("cmd");
        c.raw_arg(format!("/D /S /C \"{} \"{}\"\"", set.as_deref().unwrap_or("notepad"), file.display()));
        c
    };
    #[cfg(not(windows))]
    let mut command = {
        let mut c = std::process::Command::new("sh");
        c.arg("-c").arg(format!("{} \"$1\"", set.as_deref().unwrap_or("vi"))).arg("sh").arg(file);
        c
    };
    match command.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(_) => Err("the editor ended with an error: nothing was written".into()),
        Err(e) => Err(format!("cannot open the editor: {e}").into()),
    }
}

/// By due date, then by priority; what has none comes last.
fn sort(tasks: &mut [OpenTask]) {
    tasks.sort_by_key(|t| (t.due_date.is_none(), t.due_date, t.priority == 0, t.priority));
}

fn in_period(due: Due, day: Option<NaiveDate>, today: NaiveDate) -> bool {
    match (due, day) {
        (Due::None, d) => d.is_none(),
        (_, None) => false,
        (Due::Overdue, Some(d)) => d < today,
        (Due::Today, Some(d)) => d <= today,
        (Due::Week, Some(d)) => d <= today + Days::new(7),
    }
}

/// First and last day of an event. An all-day event is stored in UTC and ends at the start of the next day.
fn days_of(e: &Event) -> (NaiveDate, NaiveDate) {
    let day = |d: DateTime<Utc>| if e.all_day { d.date_naive() } else { d.with_timezone(&Local).date_naive() };
    let end = if e.ends_at > e.starts_at {
        e.ends_at - chrono::Duration::seconds(1)
    } else {
        e.starts_at
    };
    (day(e.starts_at), day(end))
}

fn event_row(e: &Event, day: NaiveDate) -> Vec<String> {
    let (first, last) = days_of(e);
    let hours = if e.all_day || (first < day && day < last) {
        "all day".into()
    } else {
        let from = if first < day { "...".into() } else { when::clock(&e.starts_at) };
        let to = if last > day { "...".into() } else { when::clock(&e.ends_at) };
        format!("{from}-{to}")
    };
    vec![hours, e.summary.clone().unwrap_or_default(), e.location.clone().unwrap_or_default()]
}

fn task_row(t: &OpenTask, late: bool) -> Vec<String> {
    let due = t.due_date.as_ref().map(when::show_due).unwrap_or_default();
    let at = if late {
        due
    } else {
        due.split_once(' ').map_or("due", |(_, h)| h).to_string()
    };
    vec![at, t.title.clone(), format!("{} [{}]", t.board_name, short(&t.id))]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(all_day: bool, from: &str, to: &str) -> Event {
        Event {
            id: "e".into(),
            summary: None,
            location: None,
            starts_at: from.parse().unwrap(),
            ends_at: to.parse().unwrap(),
            all_day,
        }
    }

    #[test]
    fn an_all_day_event_does_not_spill_over_the_next_day() {
        let d = |s: &str| s.parse::<NaiveDate>().unwrap();
        assert_eq!(
            days_of(&event(true, "2027-01-01T00:00:00Z", "2027-01-02T00:00:00Z")),
            (d("2027-01-01"), d("2027-01-01"))
        );
        assert_eq!(
            days_of(&event(true, "2027-01-01T00:00:00Z", "2027-01-04T00:00:00Z")),
            (d("2027-01-01"), d("2027-01-03"))
        );
        assert_eq!(
            days_of(&event(true, "2027-01-01T00:00:00Z", "2027-01-01T00:00:00Z")),
            (d("2027-01-01"), d("2027-01-01"))
        );
    }

    #[test]
    fn periods_include_what_is_late() {
        let d = |n: u32| NaiveDate::from_ymd_opt(2027, 1, n);
        let today = d(10).unwrap();
        assert!(in_period(Due::Today, d(9), today) && in_period(Due::Today, d(10), today) && !in_period(Due::Today, d(11), today));
        assert!(in_period(Due::Overdue, d(9), today) && !in_period(Due::Overdue, d(10), today));
        assert!(in_period(Due::Week, d(17), today) && !in_period(Due::Week, d(18), today));
        assert!(in_period(Due::None, None, today) && !in_period(Due::Week, None, today));
    }
}
