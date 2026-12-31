//! Errors of the core. The text is meant for people and says what to do.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    Unauthenticated,
    Forbidden,
    NotFound(String),
    Invalid(String),
    Conflict(String),
    RateLimited,
    Internal(String),
}

pub type Result<T> = std::result::Result<T, CoreError>;

impl CoreError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unauthenticated => "unauthenticated",
            Self::Forbidden => "forbidden",
            Self::NotFound(_) => "not_found",
            Self::Invalid(_) => "invalid",
            Self::Conflict(_) => "conflict",
            Self::RateLimited => "rate_limited",
            Self::Internal(_) => "internal",
        }
    }

    /// Text for the caller. Internal details stay in the log.
    pub fn text(&self) -> String {
        match self {
            Self::Unauthenticated => "Bitte anmelden oder ein gültiges Token mitschicken.".into(),
            Self::Forbidden => "Dafür fehlt dir das Recht.".into(),
            Self::RateLimited => "Zu viele Fehlversuche. Bitte warte eine Minute.".into(),
            Self::Internal(_) => "Das hat nicht geklappt. Details stehen im Log.".into(),
            Self::NotFound(t) | Self::Invalid(t) | Self::Conflict(t) => t.clone(),
        }
    }
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Internal(detail) => write!(f, "internal: {detail}"),
            other => f.write_str(&other.text()),
        }
    }
}

impl std::error::Error for CoreError {}

impl From<rusqlite::Error> for CoreError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Internal(e.to_string())
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(e: serde_json::Error) -> Self {
        Self::Internal(e.to_string())
    }
}
