use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoEntry {
    pub name: String,
    pub path: String,
}

fn config_file_path() -> PathBuf {
    let base = std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join(".config").join("rust-git-graph").join("repos.json")
}

pub fn load_repos() -> Vec<RepoEntry> {
    let path = config_file_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(list) = serde_json::from_str::<Vec<RepoEntry>>(&raw) {
            return list;
        }
    }

    // Seed with common local repos if they exist
    let candidates = [
        ("jin-desktop-pet", "/home/mylian/pribadi/jin-desktop-pet"),
        ("studio_jin", "/home/mylian/pribadi/studio_jin"),
        ("money_report", "/home/mylian/pribadi/money_report"),
    ];
    let seeded: Vec<RepoEntry> = candidates
        .into_iter()
        .filter(|(_, p)| PathBuf::from(p).join(".git").exists())
        .map(|(n, p)| RepoEntry {
            name: n.to_string(),
            path: p.to_string(),
        })
        .collect();

    if !seeded.is_empty() {
        let _ = save_repos(&seeded);
    }
    seeded
}

pub fn save_repos(repos: &[RepoEntry]) -> Result<(), String> {
    let path = config_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(repos).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}
