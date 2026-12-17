mod config;
mod error;
mod git;

use axum::{
    extract::Query,
    http::{header, StatusCode},
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use config::RepoEntry;
use error::AppError;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

#[derive(Deserialize)]
struct RepoQuery {
    repo: String,
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct DiffQuery {
    repo: String,
    file: String,
    staged: Option<bool>,
}

#[derive(Deserialize)]
struct CommitDetailQuery {
    repo: String,
    hash: String,
}

#[derive(Deserialize)]
struct AddRepoBody {
    path: String,
    name: Option<String>,
}

#[derive(Deserialize)]
struct FileActionBody {
    repo: String,
    file: String,
}

#[derive(Deserialize)]
struct RepoBody {
    repo: String,
}

#[derive(Deserialize)]
struct CommitBody {
    repo: String,
    message: String,
}

#[derive(Deserialize)]
struct CheckoutBody {
    repo: String,
    branch: String,
}

#[derive(Deserialize)]
struct CredentialsBody {
    repo: String,
    username: String,
    token: String,
}

#[derive(Deserialize)]
struct TerminalBody {
    repo: String,
    command: String,
}

async fn index() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

async fn jin_mascot_png() -> impl IntoResponse {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "image/png")],
        include_bytes!("../static/jin-mascot.png").as_slice(),
    )
}

async fn icon_png() -> impl IntoResponse {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "image/png")],
        include_bytes!("../icon.png").as_slice(),
    )
}

async fn list_repos() -> Json<Vec<RepoEntry>> {
    Json(config::load_repos())
}

async fn add_repo(Json(body): Json<AddRepoBody>) -> Result<Json<Vec<RepoEntry>>, AppError> {
    let trimmed = body.path.trim().to_string();
    let p = Path::new(&trimmed);
    if !p.join(".git").exists() {
        return Err(AppError::bad_request(format!(
            "Not a valid git repository: {trimmed}"
        )));
    }
    let name = body
        .name
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| {
            p.file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| trimmed.clone())
        });

    let mut repos = config::load_repos();
    if !repos.iter().any(|r| r.path == trimmed) {
        repos.push(RepoEntry {
            name,
            path: trimmed,
        });
        config::save_repos(&repos).map_err(AppError::internal)?;
    }
    Ok(Json(repos))
}

async fn remove_repo(Json(body): Json<RepoBody>) -> Result<Json<Vec<RepoEntry>>, AppError> {
    let mut repos = config::load_repos();
    repos.retain(|r| r.path != body.repo);
    config::save_repos(&repos).map_err(AppError::internal)?;
    Ok(Json(repos))
}

async fn api_overview(Query(q): Query<RepoQuery>) -> Result<Json<Value>, AppError> {
    let limit = q.limit.unwrap_or(150).min(500);
    let branches = git::get_branches(&q.repo)?;
    let graph = git::get_graph(&q.repo, limit)?;
    let status = git::get_status(&q.repo)?;
    Ok(Json(json!({
        "branches": branches,
        "graph": graph,
        "status": status,
    })))
}

async fn api_diff(Query(q): Query<DiffQuery>) -> Result<Json<Value>, AppError> {
    let diff = git::get_diff(&q.repo, &q.file, q.staged.unwrap_or(false))?;
    Ok(Json(json!({ "diff": diff })))
}

async fn api_commit_detail(Query(q): Query<CommitDetailQuery>) -> Result<Json<Value>, AppError> {
    let detail = git::get_commit_detail(&q.repo, &q.hash)?;
    Ok(Json(json!(detail)))
}

async fn api_stage(Json(body): Json<FileActionBody>) -> Result<Json<Value>, AppError> {
    git::stage_file(&body.repo, &body.file)?;
    Ok(Json(json!({ "ok": true })))
}

async fn api_unstage(Json(body): Json<FileActionBody>) -> Result<Json<Value>, AppError> {
    git::unstage_file(&body.repo, &body.file)?;
    Ok(Json(json!({ "ok": true })))
}

async fn api_stage_all(Json(body): Json<RepoBody>) -> Result<Json<Value>, AppError> {
    git::stage_all(&body.repo)?;
    Ok(Json(json!({ "ok": true })))
}

async fn api_commit(Json(body): Json<CommitBody>) -> Result<Json<Value>, AppError> {
    let output = git::commit(&body.repo, &body.message)?;
    Ok(Json(json!({ "ok": true, "output": output })))
}

async fn api_checkout(Json(body): Json<CheckoutBody>) -> Result<Json<Value>, AppError> {
    let output = git::checkout_branch(&body.repo, &body.branch)?;
    Ok(Json(json!({ "ok": true, "output": output })))
}

async fn api_create_branch(Json(body): Json<CheckoutBody>) -> Result<Json<Value>, AppError> {
    let output = git::create_branch(&body.repo, &body.branch)?;
    Ok(Json(json!({ "ok": true, "output": output })))
}

async fn api_fetch(Json(body): Json<RepoBody>) -> Result<Json<Value>, AppError> {
    let output = git::fetch_repo(&body.repo)?;
    Ok(Json(json!({ "ok": true, "output": output })))
}

async fn api_pull(Json(body): Json<RepoBody>) -> Result<Json<Value>, AppError> {
    let output = git::pull_repo(&body.repo)?;
    Ok(Json(json!({ "ok": true, "output": output })))
}

async fn api_push(Json(body): Json<RepoBody>) -> Result<Json<Value>, AppError> {
    let output = git::push_repo(&body.repo)?;
    Ok(Json(json!({ "ok": true, "output": output })))
}

async fn api_credentials(Json(body): Json<CredentialsBody>) -> Result<Json<Value>, AppError> {
    git::save_credentials(&body.repo, &body.username, &body.token)?;
    Ok(Json(json!({ "ok": true })))
}

async fn api_terminal(Json(body): Json<TerminalBody>) -> Result<Json<Value>, AppError> {
    let out = git::run_terminal(&body.repo, &body.command)?;
    Ok(Json(json!(out)))
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/", get(index))
        .route("/jin-mascot.png", get(jin_mascot_png))
        .route("/icon.png", get(icon_png))
        .route("/api/repos", get(list_repos).post(add_repo).delete(remove_repo))
        .route("/api/overview", get(api_overview))
        .route("/api/diff", get(api_diff))
        .route("/api/commit-detail", get(api_commit_detail))
        .route("/api/stage", post(api_stage))
        .route("/api/unstage", post(api_unstage))
        .route("/api/stage-all", post(api_stage_all))
        .route("/api/commit", post(api_commit))
        .route("/api/checkout", post(api_checkout))
        .route("/api/branch", post(api_create_branch))
        .route("/api/fetch", post(api_fetch))
        .route("/api/pull", post(api_pull))
        .route("/api/push", post(api_push))
        .route("/api/credentials", post(api_credentials))
        .route("/api/terminal", post(api_terminal));

    let addr = "127.0.0.1:4190";
    println!("JinGitGraph running at http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind port 4190");
    axum::serve(listener, app)
        .await
        .expect("Server error");
}
