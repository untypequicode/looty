//! Known instances and their tokens, in one file readable by its owner only.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fail::{Fail, Kind};
use crate::Res;

#[derive(Clone, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Instance {
    pub url: String,
    pub token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<Named>,
    /// Board that receives new tasks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<Named>,
}

impl Instance {
    /// An address alone, before signing in.
    pub fn at(url: &str) -> Instance {
        Instance {
            url: url.into(),
            token: String::new(),
            workspace: None,
            board: None,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(default)]
    pub instances: BTreeMap<String, Instance>,
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

pub fn path() -> Res<PathBuf> {
    if let Some(p) = env("LOOTY_CONFIG") {
        return Ok(p.into());
    }
    let dir = if cfg!(windows) {
        env("APPDATA").map(PathBuf::from)
    } else {
        env("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env("HOME").map(|h| Path::new(&h).join(".config")))
    };
    let dir = dir.ok_or("no configuration folder found; set LOOTY_CONFIG to a file path")?;
    Ok(dir.join("looty-cli").join("config.json"))
}

impl Config {
    pub fn load() -> Res<Config> {
        let path = path()?;
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                serde_json::from_str(&text).map_err(|e| format!("{} is not valid: {e}; correct it, or delete it and sign in again", path.display()).into())
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(format!("cannot read {}: {e}", path.display()).into()),
        }
    }

    pub fn save(&self) -> Res<()> {
        let path = path()?;
        write_private(&path, &serde_json::to_vec_pretty(self)?).map_err(|e| format!("cannot write {}: {e}", path.display()).into())
    }

    /// The instance to use, with its name in the file. `LOOTY_URL` and `LOOTY_API_TOKEN` replace the file (scripts, CI).
    pub fn select(&self, wanted: Option<&str>) -> Res<(Option<String>, Instance)> {
        if wanted.is_none() {
            match (env("LOOTY_URL"), env("LOOTY_API_TOKEN")) {
                (Some(url), Some(token)) => {
                    let instance = Instance {
                        url: check_url(&url, env("LOOTY_ALLOW_HTTP").as_deref() == Some("1"))?,
                        token,
                        workspace: None,
                        board: None,
                    };
                    return Ok((None, instance));
                }
                (None, None) => {}
                _ => return Err("set both LOOTY_URL and LOOTY_API_TOKEN, or neither".into()),
            }
        }
        let name = match wanted.or(self.default.as_deref()) {
            Some(n) => n,
            None => {
                let hint = format!("not signed in; run: {} login https://your-instance", crate::program());
                return Err(Fail::new(Kind::SignIn, hint));
            }
        };
        let instance = self.instances.get(name).ok_or_else(|| {
            let known: Vec<&str> = self.instances.keys().map(String::as_str).collect();
            format!("unknown instance \"{name}\" (known: {})", known.join(", "))
        })?;
        Ok((Some(name.to_string()), instance.clone()))
    }
}

/// Written next to the target then renamed: an interruption never leaves half a file, and the token is never
/// readable by others, even for an instant.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // A file kept elsewhere and linked here stays a link.
    let real = std::fs::canonicalize(path).ok().filter(|_| path.is_symlink());
    let path = real.as_deref().unwrap_or(path);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let done = options.open(&tmp).and_then(|mut f| {
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        replace(&tmp, path)
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

/// Windows refuses to replace a file that another program (antivirus, another `looty`) is reading: that lasts an instant.
fn replace(from: &Path, to: &Path) -> std::io::Result<()> {
    for _ in 0..10 {
        match std::fs::rename(from, to) {
            Err(e) if cfg!(windows) && e.kind() == std::io::ErrorKind::PermissionDenied => std::thread::sleep(std::time::Duration::from_millis(50)),
            done => return done,
        }
    }
    std::fs::rename(from, to)
}

/// The address of the instance, from the one of any of its pages as copied from a browser.
pub fn instance_of(url: &str) -> &str {
    let from = url.find("://").map_or(0, |i| i + 3);
    let end = ["/w/", "/login", "/?", "/#"].iter().filter_map(|p| url[from..].find(p)).min();
    end.map_or(url, |i| &url[..from + i])
}

/// Address without a trailing slash. Plain http would send the token in clear: only on this machine, unless accepted.
pub fn check_url(url: &str, allow_http: bool) -> Res<String> {
    let (scheme, rest) = url.trim().split_once("://").unwrap_or(("https", url.trim()));
    let rest = rest.trim_end_matches('/');
    let url = format!("{scheme}://{rest}");
    let host = rest.split('/').next().unwrap_or("");
    if host.is_empty() || host.contains(['@', '?', '#', ' ', '\\']) || rest.contains(['?', '#']) {
        return Err(format!("\"{url}\" is not the address of an instance").into());
    }
    let local = ["localhost", "127.0.0.1", "[::1]"]
        .iter()
        .any(|h| host == *h || host.strip_prefix(h).is_some_and(|p| p.starts_with(':')));
    match scheme {
        "https" => Ok(url),
        "http" if local || allow_http => Ok(url),
        "http" => {
            Err("http:// would send your token in clear; use https://, or --allow-http (LOOTY_ALLOW_HTTP=1 without a file) on a network you trust".into())
        }
        _ => Err(format!("\"{url}\" is not an https:// address").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_normalized_and_clear_text_is_refused() {
        assert_eq!(check_url("looty.example.org/", false).unwrap(), "https://looty.example.org");
        assert_eq!(check_url("http://localhost:3111", false).unwrap(), "http://localhost:3111");
        assert_eq!(check_url("http://[::1]:3111", false).unwrap(), "http://[::1]:3111");
        assert_eq!(instance_of("https://looty.example.org/w/1/my-tasks?task=2"), "https://looty.example.org");
        assert_eq!(instance_of("looty.example.org/login?redirect=/"), "looty.example.org");
        assert_eq!(instance_of("https://login.example.org/"), "https://login.example.org/");
        assert!(check_url("http://looty.example.org", false).is_err());
        assert!(check_url("http://looty.example.org", true).is_ok());
        assert!(check_url("http://localhost.example.org", false).is_err());
        assert!(check_url("http://127.0.0.1@evil.example", false).is_err());
        assert!(check_url("ftp://looty.example.org", true).is_err());
        assert!(check_url("https://", false).is_err());
    }

    #[test]
    fn a_saved_file_is_replaced_and_private() {
        let dir = std::env::temp_dir().join(format!("looty-cli-test-{}", std::process::id()));
        let file = dir.join("deep").join("config.json");
        write_private(&file, b"one").unwrap();
        write_private(&file, b"two").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"two");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
