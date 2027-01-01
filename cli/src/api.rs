//! Calls to the instance's HTTP API.

use std::io::IsTerminal;
use std::time::Duration;

use serde_json::Value;
use ureq::tls::{RootCerts, TlsConfig};
use ureq::Timeout;

use crate::config::Instance;
use crate::fail::{Fail, Kind};
use crate::Res;

pub struct Api {
    agent: ureq::Agent,
    pub url: String,
    token: String,
}

impl Api {
    pub fn new(instance: &Instance) -> Api {
        // Marked deprecated for its lack of post-quantum algorithms; aws-lc would need a C toolchain on every target.
        #[allow(deprecated)]
        // Fails only if a provider is already installed, which is as good.
        let _ = rustls::crypto::ring::default_provider().install_default();
        // The system's certificates, so that an instance signed by a private authority works.
        let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build();
        let config = ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(Duration::from_secs(60)))
            .timeout_connect(Some(Duration::from_secs(10)))
            .user_agent(concat!("looty-cli/", env!("CARGO_PKG_VERSION")))
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .build();
        Api {
            agent: config.into(),
            url: instance.url.clone(),
            token: instance.token.clone(),
        }
    }

    /// Whether a Looty instance answers at this address, asked without the token.
    pub fn check(&self) -> Res<()> {
        let got = self.send(Replay::Safe, || self.agent.get(format!("{}/api/auth/providers", self.url)).call());
        match got {
            Ok(Value::Array(_)) => Ok(()),
            Err(e) if e.kind == Kind::Unreachable || e.kind == Kind::Other => Err(e),
            // This route is public: a refusal comes from another site, or from a sign-in page placed in front of the instance.
            _ => Err(format!("{} does not answer like a Looty instance", self.url).into()),
        }
    }

    pub fn get(&self, path: &str) -> Res<Value> {
        self.query(path, &[])
    }

    pub fn query(&self, path: &str, query: &[(&str, &str)]) -> Res<Value> {
        self.send(Replay::Safe, || {
            let mut req = self.agent.get(format!("{}{path}", self.url));
            for (k, v) in query {
                req = req.query(k, v);
            }
            req.header("Authorization", self.bearer()).call()
        })
    }

    /// Creates something whose `id` is in the body: the instance recognizes a second sending and creates nothing more.
    pub fn create(&self, path: &str, body: &Value) -> Res<Value> {
        debug_assert!(body["id"].is_string());
        self.send(Replay::Safe, || {
            let req = self.agent.post(format!("{}{path}", self.url));
            req.header("Authorization", self.bearer()).send_json(body)
        })
    }

    pub fn put(&self, path: &str, body: Option<&Value>, replay: Replay) -> Res<Value> {
        self.send(replay, || {
            let req = self.agent.put(format!("{}{path}", self.url)).header("Authorization", self.bearer());
            match body {
                Some(b) => req.send_json(b),
                None => req.send_empty(),
            }
        })
    }

    fn bearer(&self) -> String {
        format!("Bearer {}", self.token)
    }

    /// An instance that restarts is away for a few seconds: short waits get past it.
    fn send(&self, replay: Replay, call: impl Fn() -> Answer) -> Res<Value> {
        let mut waits = WAITS.iter();
        loop {
            let (fail, again) = match self.read(call()) {
                Ok(v) => return Ok(v),
                Err(x) => x,
            };
            let asked = match again {
                Again::Never => return Err(fail),
                Again::IfSafe if replay == Replay::Once => {
                    return Err(Fail { unsure: true, ..fail });
                }
                Again::IfSafe | Again::NotHandled => None,
                Again::After(d) => Some(d),
            };
            let Some(wait) = waits.next() else { return Err(fail) };
            let wait = match asked {
                Some(d) if d > LONGEST_WAIT => return Err(fail),
                Some(d) => d.max(spread(*wait)),
                None => spread(*wait),
            };
            if std::io::stderr().is_terminal() {
                eprintln!("{} is not ready; trying again...", self.url);
            }
            std::thread::sleep(wait);
        }
    }

    fn read(&self, res: Answer) -> Result<Value, (Fail, Again)> {
        let away = |message: String| Fail::new(Kind::Unreachable, message);
        let mut res = res.map_err(|e| {
            let again = match &e {
                ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => Again::NotHandled,
                ureq::Error::Io(io) if io.kind() == std::io::ErrorKind::ConnectionRefused => Again::NotHandled,
                // Already long: the person decides.
                ureq::Error::Timeout(Timeout::Connect | Timeout::Resolve) => Again::Never,
                ureq::Error::Timeout(_) | ureq::Error::Io(_) | ureq::Error::Protocol(_) => Again::IfSafe,
                _ => Again::Never,
            };
            (away(format!("cannot reach {}: {e}", self.url)), again)
        })?;
        let status = res.status().as_u16();
        let header = |name: &str| res.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
        if (300..400).contains(&status) {
            let to = header("location").unwrap_or_else(|| "another address".into());
            return Err((format!("{} redirects to {to}; sign in with the final address", self.url).into(), Again::Never));
        }
        let after = header("retry-after").and_then(|v| v.trim().parse().ok()).map(Duration::from_secs);
        let text = res
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_string()
            .map_err(|e| (away(format!("the answer of {} was cut short: {e}", self.url)), Again::IfSafe))?;
        let json: Option<Value> = serde_json::from_str(&text).ok();
        if (200..300).contains(&status) {
            return match json {
                Some(v) => Ok(v),
                None if text.is_empty() => Ok(Value::Null),
                None => Err((format!("{} does not answer like a Looty instance", self.url).into(), Again::Never)),
            };
        }
        let code = json.as_ref().and_then(|v| v["error"].as_str()).unwrap_or("");
        match status {
            429 => Err((explain(status, code), Again::After(after.unwrap_or_default()))),
            502..=504 => Err((away(format!("{} is not available for now ({status})", self.url)), Again::IfSafe)),
            _ => Err((explain(status, code), Again::Never)),
        }
    }
}

type Answer = Result<ureq::http::Response<ureq::Body>, ureq::Error>;

/// Whether the same request may be sent twice.
#[derive(Clone, Copy, PartialEq)]
pub enum Replay {
    Safe,
    /// A second sending would undo the first one, or do it twice.
    Once,
}

enum Again {
    Never,
    /// The instance may have handled it.
    IfSafe,
    /// It surely did not.
    NotHandled,
    /// It said when to come back.
    After(Duration),
}

const WAITS: [Duration; 3] = [Duration::from_millis(500), Duration::from_millis(1500), Duration::from_secs(4)];
const LONGEST_WAIT: Duration = Duration::from_secs(30);

/// Between half and the whole of a wait, so that the clients of a restarting instance do not all come back together.
fn spread(wait: Duration) -> Duration {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    wait / 2 + wait.mul_f64(f64::from(now.subsec_micros() % 1000) / 2000.0)
}

fn explain(status: u16, code: &str) -> Fail {
    let kind = match (status, code) {
        (401, _) | (_, "token_expired" | "token_read_only") => Kind::SignIn,
        // A known route says what is missing; an unknown one has no body.
        (404 | 405, "") => Kind::Outdated,
        _ => Kind::Refused,
    };
    Fail::new(kind, reason(status, code))
}

fn reason(status: u16, code: &str) -> String {
    let login = format!("{} login", crate::program());
    match code {
        "token_expired" => return format!("this token has expired; create another one and run: {login}"),
        "token_read_only" => return format!("this token is read-only; create one that can write and run: {login}"),
        _ => {}
    }
    let known = match code {
        "token_workspace_scope" => "this token does not reach that workspace",
        "open_subtasks" => "complete its sub-tasks first",
        "page_has_more_than_text" => {
            "not written: this page holds images, embeds, colours or comments that Markdown would lose; use --append, or edit it in Looty"
        }
        "page_is_a_presentation" => "this page is a presentation: it has no text of its own",
        "page_is_a_portal" => "this page is a portal: it has no text of its own",
        "markdown_too_large" => "this text is too long for a page (500 kB at most)",
        c if c.starts_with("page_not_convertible") => "not written: this old page holds more than text; open it once in Looty, then try again",
        c if c.starts_with("page_changed_meanwhile") => "not written: someone changed the page at the same time; try again",
        _ => "",
    };
    if !known.is_empty() {
        return known.into();
    }
    match (status, code) {
        (401, _) => format!("the instance refuses this token (revoked?); run: {login}"),
        (403, _) => "you do not have the right to do this".into(),
        (404 | 405, "") => "the instance does not know this request: it needs an update".into(),
        (404, _) => "not found, or not shared with you".into(),
        (429, _) => "too many requests; wait a moment".into(),
        (_, "") => format!("the instance answered with an error ({status})"),
        _ => format!("refused by the instance: {code}"),
    }
}
