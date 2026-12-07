use serde::{Serialize, Serializer};
use std::fmt;

/// User-readable error returned by every command.
#[derive(Debug)]
pub enum AppError {
    Message(String),
}

impl AppError {
    pub fn new(msg: impl Into<String>) -> Self {
        AppError::Message(msg.into())
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Message(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for AppError {}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::new(format!("File or process error: {e}"))
    }
}
