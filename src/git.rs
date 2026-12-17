use crate::error::AppError;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Debug, Serialize)]
pub struct BranchInfo {
    pub name: String,
    pub is_current: bool,
    pub is_remote: bool,
}

#[derive(Debug, Serialize)]
pub struct CommitNode {
    pub hash: String,
    pub short_hash: String,
    pub parents: Vec<String>,
    pub author: String,
    pub date: String,
    pub subject: String,
    pub refs: Vec<String>,
    pub lane: usize,
    pub parent_lanes: Vec<(String, usize)>,
}

#[derive(Debug, Serialize)]
pub struct StatusFile {
    pub path: String,
    pub status: String,
    pub staged: bool,
}

#[derive(Debug, Serialize)]
pub struct RepoStatus {
    pub current_branch: String,
    pub ahead: usize,
    pub behind: usize,
    pub staged: Vec<StatusFile>,
    pub unstaged: Vec<StatusFile>,
}

#[derive(Debug, Serialize)]
pub struct CommitDetail {
    pub hash: String,
    pub author: String,
    pub date: String,
    pub subject: String,
    pub body: String,
    pub diff: String,
}

fn run_git(repo_path: &str, args: &[&str]) -> Result<String, AppError> {
    if !Path::new(repo_path).join(".git").exists() {
        return Err(AppError::bad_request(format!(
            "Not a git repository: {repo_path}"
        )));
    }
    let output = Command::new("git")
        .arg("-C")
        .arg(repo_path)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| AppError::internal(format!("Failed to execute git: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let msg = if stderr.is_empty() { stdout } else { stderr };
        return Err(AppError::bad_request(msg));
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn run_git_combined(repo_path: &str, args: &[&str]) -> Result<String, AppError> {
    if !Path::new(repo_path).join(".git").exists() {
        return Err(AppError::bad_request(format!(
            "Not a git repository: {repo_path}"
        )));
    }
    let output = Command::new("git")
        .arg("-C")
        .arg(repo_path)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| AppError::internal(format!("Failed to execute git: {e}")))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let combined = [stdout, stderr]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");

    if !output.status.success() {
        return Err(AppError::bad_request(if combined.is_empty() {
            "Git command failed".to_string()
        } else {
            combined
        }));
    }
    Ok(combined)
}

pub fn get_branches(repo_path: &str) -> Result<Vec<BranchInfo>, AppError> {
    let out = run_git(
        repo_path,
        &[
            "branch",
            "-a",
            "--format=%(HEAD)|%(refname:short)|%(refname)",
        ],
    )?;

    let mut branches = Vec::new();
    for line in out.lines() {
        let parts: Vec<&str> = line.splitn(3, '|').collect();
        if parts.len() < 3 {
            continue;
        }
        let is_current = parts[0].trim() == "*";
        let name = parts[1].trim().to_string();
        let full_ref = parts[2].trim();
        if name.contains("HEAD detached") || full_ref.ends_with("/HEAD") {
            continue;
        }
        branches.push(BranchInfo {
            name,
            is_current,
            is_remote: full_ref.starts_with("refs/remotes/"),
        });
    }
    Ok(branches)
}

pub fn get_graph(repo_path: &str, limit: usize) -> Result<Vec<CommitNode>, AppError> {
    let limit_str = limit.to_string();
    let out = run_git(
        repo_path,
        &[
            "log",
            "--all",
            "--topo-order",
            "-n",
            &limit_str,
            "--date=short",
            "--pretty=format:%H%x1f%h%x1f%P%x1f%an%x1f%ad%x1f%s%x1f%D",
        ],
    );

    let raw = match out {
        Ok(s) => s,
        Err(e) if e.message.contains("does not have any commits yet") => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };

    let mut nodes = Vec::new();
    let mut active_lanes: Vec<Option<String>> = Vec::new();
    let mut hash_to_lane: HashMap<String, usize> = HashMap::new();

    for line in raw.lines() {
        let fields: Vec<&str> = line.split('\x1f').collect();
        if fields.len() < 7 {
            continue;
        }
        let hash = fields[0].to_string();
        let short_hash = fields[1].to_string();
        let parents: Vec<String> = fields[2]
            .split_whitespace()
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        let author = fields[3].to_string();
        let date = fields[4].to_string();
        let subject = fields[5].to_string();
        let refs: Vec<String> = fields[6]
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();

        // Determine lane for this commit
        let lane = if let Some(existing) = hash_to_lane.get(&hash).copied() {
            existing
        } else if let Some(idx) = active_lanes.iter().position(|slot| slot.is_none()) {
            active_lanes[idx] = Some(hash.clone());
            idx
        } else {
            active_lanes.push(Some(hash.clone()));
            active_lanes.len() - 1
        };

        // Free any duplicate lanes pointing to this commit
        for (idx, slot) in active_lanes.iter_mut().enumerate() {
            if idx != lane && slot.as_deref() == Some(&hash) {
                *slot = None;
            }
        }

        let mut parent_lanes = Vec::new();
        if let Some(first_parent) = parents.first() {
            active_lanes[lane] = Some(first_parent.clone());
            hash_to_lane.entry(first_parent.clone()).or_insert(lane);
            parent_lanes.push((first_parent.clone(), lane));
        } else {
            active_lanes[lane] = None;
        }

        for extra_parent in parents.iter().skip(1) {
            let p_lane = if let Some(l) = hash_to_lane.get(extra_parent).copied() {
                l
            } else if let Some(idx) = active_lanes.iter().position(|slot| slot.is_none()) {
                active_lanes[idx] = Some(extra_parent.clone());
                hash_to_lane.insert(extra_parent.clone(), idx);
                idx
            } else {
                active_lanes.push(Some(extra_parent.clone()));
                let idx = active_lanes.len() - 1;
                hash_to_lane.insert(extra_parent.clone(), idx);
                idx
            };
            parent_lanes.push((extra_parent.clone(), p_lane));
        }

        nodes.push(CommitNode {
            hash,
            short_hash,
            parents,
            author,
            date,
            subject,
            refs,
            lane,
            parent_lanes,
        });
    }

    Ok(nodes)
}

pub fn get_status(repo_path: &str) -> Result<RepoStatus, AppError> {
    let branch_out = run_git(repo_path, &["branch", "--show-current"])
        .unwrap_or_else(|_| String::new())
        .trim()
        .to_string();
    let current_branch = if branch_out.is_empty() {
        "HEAD".to_string()
    } else {
        branch_out
    };

    let (ahead, behind) = match run_git(
        repo_path,
        &["rev-list", "--left-right", "--count", "@{upstream}...HEAD"],
    ) {
        Ok(counts) => {
            let nums: Vec<usize> = counts
                .split_whitespace()
                .filter_map(|n| n.parse().ok())
                .collect();
            if nums.len() == 2 {
                (nums[1], nums[0])
            } else {
                (0, 0)
            }
        }
        Err(_) => (0, 0),
    };

    let porcelain = run_git(repo_path, &["status", "--porcelain=v1"])?;
    let mut staged = Vec::new();
    let mut unstaged = Vec::new();

    for line in porcelain.lines() {
        if line.len() < 4 {
            continue;
        }
        let x = line.chars().next().unwrap_or(' ');
        let y = line.chars().nth(1).unwrap_or(' ');
        let file_path = line[3..].trim().to_string();

        if x != ' ' && x != '?' {
            staged.push(StatusFile {
                path: file_path.clone(),
                status: x.to_string(),
                staged: true,
            });
        }
        if y != ' ' || x == '?' {
            unstaged.push(StatusFile {
                path: file_path,
                status: if x == '?' { "U".to_string() } else { y.to_string() },
                staged: false,
            });
        }
    }

    Ok(RepoStatus {
        current_branch,
        ahead,
        behind,
        staged,
        unstaged,
    })
}

pub fn get_diff(repo_path: &str, file: &str, staged: bool) -> Result<String, AppError> {
    if staged {
        return run_git(repo_path, &["diff", "--cached", "--", file]);
    }
    let diff = run_git(repo_path, &["diff", "--", file])?;
    if !diff.is_empty() {
        return Ok(diff);
    }
    // Untracked file preview
    let full = Path::new(repo_path).join(file);
    if full.is_file() {
        let content = std::fs::read_to_string(&full)
            .unwrap_or_else(|_| "<binary or unreadable file>".to_string());
        let formatted: String = content
            .lines()
            .take(300)
            .map(|l| format!("+{l}\n"))
            .collect();
        return Ok(format!("--- /dev/null\n+++ b/{file}\n@@ -0,0 +1,{} @@\n{formatted}", content.lines().count()));
    }
    Ok(String::new())
}

pub fn get_commit_detail(repo_path: &str, hash: &str) -> Result<CommitDetail, AppError> {
    let meta = run_git(
        repo_path,
        &["show", "-s", "--format=%H%x1f%an%x1f%ad%x1f%s%x1f%b", "--date=iso", hash],
    )?;
    let parts: Vec<&str> = meta.split('\x1f').collect();
    let diff = run_git(repo_path, &["show", "--format=", "--stat", "--patch", hash])?;

    Ok(CommitDetail {
        hash: parts.first().copied().unwrap_or(hash).to_string(),
        author: parts.get(1).copied().unwrap_or("").to_string(),
        date: parts.get(2).copied().unwrap_or("").to_string(),
        subject: parts.get(3).copied().unwrap_or("").to_string(),
        body: parts.get(4).copied().unwrap_or("").trim().to_string(),
        diff,
    })
}

pub fn stage_file(repo_path: &str, file: &str) -> Result<(), AppError> {
    run_git(repo_path, &["add", "--", file])?;
    Ok(())
}

pub fn unstage_file(repo_path: &str, file: &str) -> Result<(), AppError> {
    run_git(repo_path, &["reset", "HEAD", "--", file])?;
    Ok(())
}

pub fn stage_all(repo_path: &str) -> Result<(), AppError> {
    run_git(repo_path, &["add", "-A"])?;
    Ok(())
}

pub fn commit(repo_path: &str, message: &str) -> Result<String, AppError> {
    if message.trim().is_empty() {
        return Err(AppError::bad_request("Commit message cannot be empty"));
    }
    run_git(repo_path, &["commit", "-m", message.trim()])
}

pub fn checkout_branch(repo_path: &str, branch: &str) -> Result<String, AppError> {
    let target = branch.strip_prefix("origin/").unwrap_or(branch);
    run_git_combined(repo_path, &["checkout", target])
}

pub fn create_branch(repo_path: &str, name: &str) -> Result<String, AppError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AppError::bad_request("Branch name cannot be empty"));
    }
    run_git_combined(repo_path, &["checkout", "-b", trimmed])
}

pub fn fetch_repo(repo_path: &str) -> Result<String, AppError> {
    run_git_combined(repo_path, &["fetch", "--all", "--prune"])
}

pub fn pull_repo(repo_path: &str) -> Result<String, AppError> {
    run_git_combined(repo_path, &["pull"])
}

pub fn push_repo(repo_path: &str) -> Result<String, AppError> {
    let branch = run_git(repo_path, &["branch", "--show-current"])?
        .trim()
        .to_string();
    if branch.is_empty() {
        return Err(AppError::bad_request("Cannot push detached HEAD"));
    }
    run_git_combined(repo_path, &["push", "-u", "origin", &branch])
}

pub fn save_credentials(repo_path: &str, username: &str, token: &str) -> Result<(), AppError> {
    use std::io::Write;

    let user = username.trim();
    let pass = token.trim();
    if user.is_empty() || pass.is_empty() {
        return Err(AppError::bad_request("Username and Token are required"));
    }

    let remote_url = run_git(repo_path, &["remote", "get-url", "origin"])?
        .trim()
        .to_string();
    let host = remote_url
        .strip_prefix("https://")
        .or_else(|| remote_url.strip_prefix("http://"))
        .and_then(|s| s.split('/').next())
        .and_then(|s| s.split('@').last())
        .unwrap_or("github.com");

    run_git(repo_path, &["config", "--global", "credential.helper", "store"])?;

    let mut child = Command::new("git")
        .args(["credential", "approve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| AppError::internal(format!("Failed to run git credential: {e}")))?;

    if let Some(mut stdin) = child.stdin.take() {
        let payload = format!("protocol=https\nhost={host}\nusername={user}\npassword={pass}\n\n");
        stdin
            .write_all(payload.as_bytes())
            .map_err(|e| AppError::internal(format!("Failed to write credentials: {e}")))?;
    }

    let out = child
        .wait_with_output()
        .map_err(|e| AppError::internal(format!("Failed waiting for git credential: {e}")))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(AppError::bad_request(err));
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct TerminalOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
}

pub fn run_terminal(repo_path: &str, command: &str) -> Result<TerminalOutput, AppError> {
    if !Path::new(repo_path).exists() {
        return Err(AppError::bad_request(format!("Directory not found: {repo_path}")));
    }
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err(AppError::bad_request("Command cannot be empty"));
    }

    let output = Command::new("bash")
        .arg("-lc")
        .arg(trimmed)
        .current_dir(repo_path)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| AppError::internal(format!("Failed to execute command: {e}")))?;

    Ok(TerminalOutput {
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        exit_code: output.status.code().unwrap_or(-1),
    })
}
