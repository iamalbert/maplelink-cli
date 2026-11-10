//! Session persistence for MapleLink CLI.

use std::path::PathBuf;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CliGameAccount {
    pub id: String,
    pub sn: String,
    pub display_name: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CliSession {
    pub token: String,
    pub expires_at: DateTime<Utc>,
    pub account_name: String,
    pub session_key: Option<String>,
    pub cookies: Vec<String>,
    pub cached_accounts: Vec<CliGameAccount>,
}

impl CliSession {
    pub fn is_expired(&self) -> bool {
        Utc::now() >= self.expires_at
    }

    pub fn time_remaining_secs(&self) -> i64 {
        (self.expires_at - Utc::now()).num_seconds()
    }
}

/// Resolve the path to `cli_session.json` based on the OS.
pub fn session_file_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local)
                .join("com.maplelink.app")
                .join("cli_session.json");
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(config_home) = std::env::var("XDG_CONFIG_HOME") {
            return PathBuf::from(config_home)
                .join("maplelink")
                .join("cli_session.json");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".config")
                .join("maplelink")
                .join("cli_session.json");
        }
    }

    PathBuf::from("cli_session.json")
}

pub fn load_session() -> Result<CliSession, String> {
    let path = session_file_path();
    if !path.exists() {
        return Err("No active session found. Please run 'maplelink-cli login' first.".into());
    }

    let data = std::fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read session file: {e}"))?;

    serde_json::from_str(&data)
        .map_err(|e| format!("Failed to parse session file: {e}"))
}

pub fn save_session(session: &CliSession) -> Result<(), String> {
    let path = session_file_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config directory: {e}"))?;
    }

    let json = serde_json::to_string_pretty(session)
        .map_err(|e| format!("Failed to serialize session: {e}"))?;

    std::fs::write(&path, json)
        .map_err(|e| format!("Failed to write session file: {e}"))?;

    Ok(())
}

pub fn delete_session() -> Result<(), String> {
    let path = session_file_path();
    if path.exists() {
        std::fs::remove_file(&path)
            .map_err(|e| format!("Failed to remove session file: {e}"))?;
    }
    Ok(())
}
