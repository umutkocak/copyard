//! The folders macOS wants apps to use.

use std::{env, path::PathBuf};

/// Where Copyard keeps its clips and settings.
pub fn data() -> PathBuf {
    library().join("Application Support/Copyard")
}

/// Where the system looks for programs to start at login.
pub fn launch_agents() -> PathBuf {
    library().join("LaunchAgents")
}

fn library() -> PathBuf {
    let home = env::home_dir().filter(|home| home.is_absolute());
    home.unwrap_or_else(|| PathBuf::from("/")).join("Library")
}
