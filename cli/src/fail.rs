//! What went wrong, in words for the person and as an exit code for scripts.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Other,
    /// The instance answered, and said no.
    Refused,
    /// No answer, or only from what stands in front of the instance: trying later may work.
    Unreachable,
    /// No token, or one that no longer works.
    SignIn,
    /// The instance does not know this route.
    Outdated,
}

#[derive(Debug)]
pub struct Fail {
    pub kind: Kind,
    pub message: String,
    /// The request may have been carried out all the same.
    pub unsure: bool,
}

impl Fail {
    pub fn new(kind: Kind, message: impl Into<String>) -> Fail {
        Fail {
            kind,
            message: message.into(),
            unsure: false,
        }
    }

    /// The same failure, told with what was being done.
    pub fn told(self, tell: impl FnOnce(&str) -> String) -> Fail {
        Fail {
            message: tell(&self.message),
            ..self
        }
    }

    pub fn exit_code(&self) -> i32 {
        match self.kind {
            Kind::Unreachable => 3,
            Kind::SignIn => 4,
            _ => 1,
        }
    }
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<String> for Fail {
    fn from(message: String) -> Fail {
        Fail::new(Kind::Other, message)
    }
}

impl From<&str> for Fail {
    fn from(message: &str) -> Fail {
        Fail::new(Kind::Other, message)
    }
}

impl From<std::io::Error> for Fail {
    fn from(e: std::io::Error) -> Fail {
        e.to_string().into()
    }
}

impl From<std::string::FromUtf8Error> for Fail {
    fn from(e: std::string::FromUtf8Error) -> Fail {
        e.to_string().into()
    }
}

impl From<serde_json::Error> for Fail {
    fn from(e: serde_json::Error) -> Fail {
        format!("unexpected answer from the instance ({e}); this program or the instance may need an update").into()
    }
}
