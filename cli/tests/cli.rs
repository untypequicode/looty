//! The real program against a small fake instance: what is sent, what is printed, what is refused.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

const TOKEN: &str = "looty_test";
const WS: &str = "11111111-0000-4000-8000-000000000001";
const PAGE: &str = "22222222-0000-4000-8000-000000000001";

/// What goes wrong with the next request to a route.
#[derive(Clone, Copy, PartialEq)]
enum Fault {
    Status(u16),
    /// The connection closes before the instance does anything.
    Lost,
    /// The instance does the work, and its answer never arrives.
    Unanswered,
}

struct Fake {
    url: String,
    routes: Arc<Mutex<HashMap<String, (u16, Value)>>>,
    faults: Arc<Mutex<Vec<(String, Fault)>>>,
    seen: Arc<Mutex<Vec<(String, Value)>>>,
    config: PathBuf,
}

fn task(id: &str, title: &str) -> Value {
    json!({ "id": id, "title": title, "due_date": "2020-01-31T12:00:00Z", "priority": 1, "is_completed": false, "board_id": "b", "board_name": "Home",
        "column_name": "To do", "is_per_person": false, "assigned_to_me": true, "done_by_me": false, "is_blocked": title == "Blocked", "labels": [] })
}

fn routes() -> HashMap<String, (u16, Value)> {
    let tasks =
        json!({ "tasks": [task("aaaaaaaa-0000-4000-8000-000000000001", "Buy \u{1b}[31mmilk"), task("bbbbbbbb-0000-4000-8000-000000000002", "Blocked")] });
    let ok = |v: Value| (200, v);
    HashMap::from([
        (
            "GET /api/auth/me".into(),
            ok(json!({ "authenticated": true, "user": { "id": "u1", "name": "Ana" } })),
        ),
        (
            "GET /api/workspaces".into(),
            ok(json!({ "workspaces": [{ "id": WS, "name": "Team", "role": "owner" }, { "id": "g", "name": "Elsewhere", "role": "guest" }] })),
        ),
        (format!("GET /api/workspaces/{WS}/my_tasks"), ok(tasks)),
        (
            "PUT /api/boards/tasks/aaaaaaaa-0000-4000-8000-000000000001/toggle_validation".into(),
            ok(json!({ "is_completed": true })),
        ),
        (
            "PUT /api/boards/tasks/bbbbbbbb-0000-4000-8000-000000000002/toggle_validation".into(),
            ok(json!({ "is_completed": true })),
        ),
        (
            "GET /api/boards/tasks/cccccccc-0000-4000-8000-000000000003".into(),
            ok(json!({ "is_completed": true })),
        ),
        (format!("GET /api/workspaces/{WS}/boards"), ok(json!([{ "id": "b1", "name": "Home" }]))),
        (
            "GET /api/boards/b1".into(),
            ok(json!({ "columns": [{ "id": "c1", "name": "To do" }], "labels": [{ "id": "l1", "name": "Shop" }] })),
        ),
        (
            "POST /api/boards/columns/c1/tasks".into(),
            ok(json!({ "id": "dddddddd-0000", "title": "Call Zoé" })),
        ),
        (
            format!("GET /api/pages/{PAGE}/markdown"),
            ok(json!({ "markdown": "# Été\n\nText", "omitted": [] })),
        ),
        (format!("PUT /api/pages/{PAGE}/markdown"), ok(json!({ "id": PAGE, "workspace_id": WS }))),
    ])
}

impl Fake {
    fn start(name: &str) -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
        let log = seen.clone();
        let (known, broken) = (Arc::new(Mutex::new(routes())), Arc::<Mutex<Vec<(String, Fault)>>>::default());
        let (routes, faults) = (known.clone(), broken.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let (mut length, mut signed) = (0, false);
                loop {
                    let mut h = String::new();
                    reader.read_line(&mut h).unwrap();
                    let h = h.trim();
                    if h.is_empty() {
                        break;
                    }
                    let (k, v) = h.split_once(':').unwrap();
                    match k.to_ascii_lowercase().as_str() {
                        "content-length" => length = v.trim().parse().unwrap(),
                        "authorization" => signed = v.trim() == format!("Bearer {TOKEN}"),
                        _ => {}
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let target = first.rsplit_once(' ').unwrap().0;
                let key = target.split('?').next().unwrap().to_string();
                let fault = {
                    let mut all = broken.lock().unwrap();
                    all.iter().position(|(k, _)| *k == key).map(|i| all.remove(i).1)
                };
                match fault {
                    Some(Fault::Lost) => continue,
                    Some(Fault::Status(code)) => {
                        write!(stream, "HTTP/1.1 {code} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                        continue;
                    }
                    _ => {}
                }
                let (status, mut answer) = if key == "GET /api/auth/providers" {
                    assert!(!signed, "the token is not sent before the address is known to be good");
                    (200, json!([]))
                } else if signed {
                    known.lock().unwrap().get(&key).cloned().unwrap_or((404, json!({ "error": "not_found" })))
                } else {
                    (401, json!({ "error": "unauthorized" }))
                };
                if let Some(tasks) = answer.get_mut("tasks").and_then(Value::as_array_mut) {
                    // Toggled once, a task is no longer open; twice, it is open again.
                    let seen = log.lock().unwrap();
                    tasks.retain(|t| {
                        let id = t["id"].as_str().unwrap();
                        seen.iter().filter(|(k, _)| k.contains(id) && k.ends_with("toggle_validation")).count() % 2 == 0
                    });
                }
                log.lock().unwrap().push((key, serde_json::from_slice(&body).unwrap_or(Value::Null)));
                if fault == Some(Fault::Unanswered) {
                    continue;
                }
                let answer = answer.to_string();
                write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                    answer.len()
                )
                .unwrap();
            }
        });
        let config = std::env::temp_dir()
            .join(format!("looty-cli-it-{}-{name}", std::process::id()))
            .join("config.json");
        Fake {
            url,
            routes,
            faults,
            seen,
            config,
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_looty"));
        c.args(args).env("LOOTY_CONFIG", &self.config);
        for v in [
            "LOOTY_URL",
            "LOOTY_API_TOKEN",
            "LOOTY_ALLOW_HTTP",
            "LOOTY_WORKSPACE",
            "LOOTY_INSTANCE_NAME",
            "VISUAL",
            "EDITOR",
        ] {
            c.env_remove(v);
        }
        c
    }

    fn run(&self, args: &[&str], input: &[u8]) -> Output {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // The program may stop before reading: that is not a failure of the test.
        let _ = child.stdin.take().unwrap().write_all(input);
        child.wait_with_output().unwrap()
    }

    fn signed_in(name: &str) -> Fake {
        let f = Fake::start(name);
        let out = f.run(&["login", &f.url, "--name", "test"], format!("{TOKEN}\n").as_bytes());
        assert!(out.status.success(), "{}", err(&out));
        f.seen.lock().unwrap().clear();
        f
    }

    fn fault(&self, route: &str, fault: Fault) {
        self.faults.lock().unwrap().push((route.into(), fault));
    }

    fn unsent(&self) -> Option<String> {
        std::fs::read_to_string(self.config.with_file_name("unsent.md")).ok()
    }

    fn writes(&self) -> Vec<(String, Value)> {
        self.seen.lock().unwrap().iter().filter(|(k, _)| !k.starts_with("GET")).cloned().collect()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.config.parent().unwrap());
    }
}

fn out(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn a_refused_token_is_not_kept() {
    let f = Fake::start("refused");
    let o = f.run(&["login", &f.url], b"looty_wrong");
    assert!(!o.status.success() && err(&o).contains("refuses this token"), "{}", err(&o));
    assert!(!f.config.exists());
    let o = f.run(&["task", "list"], b"");
    assert!(err(&o).contains("not signed in"), "{}", err(&o));
}

#[test]
fn a_page_address_is_enough_to_sign_in_and_another_site_is_refused_before_the_token() {
    let f = Fake::start("address");
    let o = f.run(&["login", &format!("{}/w/{WS}/my-tasks", f.url)], TOKEN.as_bytes());
    assert!(o.status.success(), "{}", err(&o));
    let o = f.run(&["login", &format!("{}/elsewhere", f.url)], TOKEN.as_bytes());
    assert!(err(&o).contains("does not answer like a Looty instance"), "{}", err(&o));
    assert!(f.seen.lock().unwrap().iter().all(|(k, _)| k != "GET /elsewhere/api/auth/me"));
}

#[test]
fn tasks_are_listed_without_terminal_codes() {
    let f = Fake::signed_in("list");
    let o = f.run(&["task", "list"], b"");
    let text = out(&o);
    assert!(
        o.status.success() && text.contains("aaaaaaaa  2020-01-31  urgent  Buy") && !text.contains('\u{1b}'),
        "{text}{}",
        err(&o)
    );
    let all: Value = serde_json::from_str(&out(&f.run(&["task", "list", "--json", "--due", "overdue"], b""))).unwrap();
    assert_eq!((all.as_array().unwrap().len(), all[0]["workspace_id"].as_str()), (2, Some(WS)));
}

#[test]
fn completing_never_reopens_a_task() {
    let f = Fake::signed_in("done");
    let o = f.run(&["task", "done", "cccccccc-0000-4000-8000-000000000003"], b"");
    assert!(o.status.success() && out(&o).contains("already done"), "{}", err(&o));
    let o = f.run(&["task", "done", "aaaaaaaa", "nothing like this"], b"");
    assert!(!o.status.success());
    let o = f.run(&["task", "done", "Blocked"], b"");
    assert!(err(&o).contains("--force"), "{}", err(&o));
    assert_eq!(f.writes(), [], "nothing is sent when one of the tasks is wrong");
    assert!(f.run(&["task", "done", "aaaaaaaa", "aaaaaaaa", "blocked", "--force"], b"").status.success());
    assert_eq!(f.writes().len(), 2, "a task named twice is toggled once");
}

#[test]
fn a_task_is_captured_with_its_details() {
    let f = Fake::signed_in("add");
    let o = f.run(
        &[
            "task",
            "add",
            "Call",
            "Zoé",
            "--due",
            "2027-01-31",
            "-p",
            "high",
            "-l",
            "shop",
            "--description",
            "-",
        ],
        "a < b".as_bytes(),
    );
    assert!(o.status.success(), "{}", err(&o));
    let (_, mut body) = f.writes().remove(0);
    assert!(body.as_object_mut().unwrap().remove("id").is_some());
    assert_eq!(
        body,
        json!({ "title": "Call Zoé", "due_date": "2027-01-31T12:00:00Z", "priority": 2, "labels": ["l1"], "description": "<p>a &lt; b</p>", "assignees": ["u1"] })
    );
}

#[test]
fn pages_go_through_pipes() {
    let f = Fake::signed_in("page");
    let o = f.run(&["page", "get", PAGE], b"");
    assert_eq!(out(&o), "# Été\n\nText\n");
    let o = f.run(&["page", "push", PAGE], b" \r\n");
    assert!(!o.status.success() && err(&o).contains("empty"), "{}", err(&o));
    assert_eq!(f.writes(), []);
    let address = format!("{}/w/{WS}/doc/{PAGE}?x=1", f.url);
    assert!(f.run(&["page", "push", &address, "--append"], "l1\r\nl2 é".as_bytes()).status.success());
    assert_eq!(f.writes()[0].1, json!({ "markdown": "l1\nl2 é", "mode": "append" }));
    let o = f.run(&["page", "get", &format!("https://elsewhere.example/w/{WS}/doc/{PAGE}")], b"");
    assert!(!o.status.success());
}

#[test]
fn scripts_need_no_configuration_file() {
    let f = Fake::start("env");
    let o = f
        .command(&["workspace", "list", "--json"])
        .env("LOOTY_URL", &f.url)
        .env("LOOTY_API_TOKEN", TOKEN)
        .output()
        .unwrap();
    assert!(o.status.success() && out(&o).contains("Team"), "{}", err(&o));
    let o = f.command(&["workspace", "list"]).env("LOOTY_URL", &f.url).output().unwrap();
    assert!(err(&o).contains("LOOTY_API_TOKEN"), "{}", err(&o));
    let mut plain = f.command(&["workspace", "list"]);
    let o = plain.env("LOOTY_URL", "http://looty.invalid").env("LOOTY_API_TOKEN", TOKEN).output().unwrap();
    assert!(err(&o).contains("LOOTY_ALLOW_HTTP=1"), "{}", err(&o));
    let o = plain.env("LOOTY_ALLOW_HTTP", "1").output().unwrap();
    assert!(!o.status.success() && !err(&o).contains("LOOTY_ALLOW_HTTP"), "{}", err(&o));
    assert!(!f.config.exists());
}

#[test]
fn completion_scripts_are_printed() {
    let f = Fake::start("completions");
    for shell in ["bash", "zsh", "fish", "powershell"] {
        assert!(out(&f.run(&["completions", shell], b"")).contains("agenda"), "{shell}");
    }
}

const MILK: &str = "aaaaaaaa-0000-4000-8000-000000000001";

#[test]
fn an_instance_that_restarts_is_waited_for() {
    let f = Fake::signed_in("restart");
    let tasks = format!("GET /api/workspaces/{WS}/my_tasks");
    f.fault(&tasks, Fault::Status(503));
    f.fault(&tasks, Fault::Lost);
    let o = f.run(&["task", "list"], b"");
    assert!(o.status.success() && out(&o).contains("Buy"), "{}", err(&o));
    for _ in 0..4 {
        f.fault(&tasks, Fault::Status(502));
    }
    let o = f.run(&["task", "list"], b"");
    assert_eq!(o.status.code(), Some(3), "{}", err(&o));
}

#[test]
fn a_task_sent_twice_is_created_once() {
    let f = Fake::signed_in("twice");
    f.fault("POST /api/boards/columns/c1/tasks", Fault::Unanswered);
    let o = f.run(&["task", "add", "Call"], b"");
    assert!(o.status.success(), "{}", err(&o));
    let sent = f.writes();
    assert_eq!(sent.len(), 2);
    assert!(sent[0].1["id"].is_string() && sent[0].1["id"] == sent[1].1["id"], "{sent:?}");
}

#[test]
fn a_task_is_completed_once_whatever_the_network_does() {
    let route = format!("PUT /api/boards/tasks/{MILK}/toggle_validation");
    for (name, fault) in [("unanswered", Fault::Unanswered), ("lost", Fault::Lost), ("busy", Fault::Status(429))] {
        let f = Fake::signed_in(name);
        f.fault(&route, fault);
        let o = f.run(&["task", "done", "aaaaaaaa"], b"");
        assert!(o.status.success() && out(&o).contains("done"), "{name}: {}", err(&o));
        assert_eq!(f.writes().len(), 1, "{name}: toggled twice, it would be open again");
    }
}

#[test]
fn piped_text_survives_a_failure() {
    let f = Fake::signed_in("unsent");
    let route = format!("PUT /api/pages/{PAGE}/markdown");
    f.fault(&route, Fault::Unanswered);
    let o = f.run(&["page", "push", PAGE, "--append"], "précieux".as_bytes());
    assert_eq!(o.status.code(), Some(3));
    assert!(err(&o).contains("may have been added") && err(&o).contains("unsent.md"), "{}", err(&o));
    assert_eq!((f.writes().len(), f.unsent().as_deref()), (1, Some("précieux")));
    f.fault(&route, Fault::Unanswered);
    assert!(f.run(&["page", "push", PAGE], b"whole").status.success(), "a whole text can be sent again");
}

#[test]
fn one_closed_workspace_does_not_hide_the_others() {
    let f = Fake::signed_in("partial");
    let spaces = json!({ "workspaces": [{ "id": "closed", "name": "Closed", "role": "member" }, { "id": WS, "name": "Team", "role": "owner" }] });
    f.routes.lock().unwrap().insert("GET /api/workspaces".into(), (200, spaces));
    f.routes
        .lock()
        .unwrap()
        .insert("GET /api/workspaces/closed/my_tasks".into(), (403, json!({ "error": "forbidden" })));
    let o = f.run(&["task", "list"], b"");
    assert!(out(&o).contains("Buy") && err(&o).contains("Closed"), "{}", err(&o));
    assert_eq!(o.status.code(), Some(1), "a script must know that something is missing");
    let o = f.run(&["task", "done", "aaaaaaaa"], b"");
    assert!(
        !o.status.success() && f.writes().is_empty(),
        "the same title may be in the workspace that was not read"
    );
}

#[test]
fn a_page_is_edited_unless_someone_changed_it_meanwhile() {
    let f = Fake::signed_in("edit");
    // The same line for sh and cmd: the name of the file follows.
    let edit = |editor: &str| f.command(&["page", "edit", PAGE]).env("EDITOR", editor).output().unwrap();
    let o = edit("echo changed>");
    assert!(o.status.success(), "{}", err(&o));
    let sent = f.writes().remove(0).1;
    assert_eq!(
        (sent["markdown"].as_str().map(str::trim), &sent["expected"]),
        (Some("changed"), &json!("# Été\n\nText"))
    );
    assert!(err(&edit("echo")).contains("Nothing changed"));
    assert_eq!(f.writes().len(), 1);
    f.routes.lock().unwrap().insert(
        format!("PUT /api/pages/{PAGE}/markdown"),
        (409, json!({ "error": "page_changed_meanwhile: x" })),
    );
    let message = err(&edit("echo mine>"));
    let kept = message.split("kept in ").nth(1).expect(&message).trim();
    assert_eq!(std::fs::read_to_string(kept).unwrap().trim(), "mine");
    std::fs::remove_file(kept).unwrap();
}

#[test]
fn exit_codes_and_status_say_what_to_do() {
    let f = Fake::signed_in("codes");
    f.routes.lock().unwrap().insert("GET /api/health".into(), (200, json!({ "version": "9.8.7" })));
    let o = f.run(&["status"], b"");
    assert!(
        o.status.success() && out(&o).contains("9.8.7") && out(&o).contains("Ana"),
        "{}{}",
        out(&o),
        err(&o)
    );
    f.routes
        .lock()
        .unwrap()
        .insert("GET /api/workspaces".into(), (401, json!({ "error": "token_expired" })));
    assert_eq!(f.run(&["task", "list"], b"").status.code(), Some(4));
    assert_eq!(f.run(&["logout"], b"").status.code(), Some(0));
    assert_eq!(f.run(&["task", "list"], b"").status.code(), Some(4));
    let o = f
        .command(&["task", "list"])
        .env("LOOTY_URL", "http://127.0.0.1:1")
        .env("LOOTY_API_TOKEN", TOKEN)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(3), "{}", err(&o));
    std::fs::write(&f.config, "{").unwrap();
    assert!(err(&f.run(&["task", "list"], b"")).contains("delete it and sign in again"));
}
