//! Background runs: the app answers a comment itself when no Claude Code
//! session is there to take it.
//!
//! A comment used to wait until its owning session was listening, which meant
//! the user had to keep a terminal open and connected for every document. Now
//! the app starts `claude -p` with no terminal: it resumes the session that
//! owns the document, or starts a new one for a file no session has touched.
//!
//! The app runs the turn. It marks the threads, calls `turn begin`, hands the
//! report to Claude with a short brief, and calls `turn end` afterwards.
//! Claude is left with the two things only it can do: decide the edit and
//! word the reply. That is what makes a background answer take seconds — the
//! skill, the acknowledgement and the bookkeeping are not model round trips.
//!
//! Rules that keep this safe:
//!
//! - Never for a document whose owner is connected. A resumed copy of a
//!   session that is open in a terminal answers correctly, but the open
//!   session never learns of it and its saved history forks.
//! - One run per document at a time. A comment that arrives during a run is
//!   picked up by the next pass, which `turn end` asks for.
//! - The run may execute one program, `sidenote`. Claude Code's allow rules
//!   say so, and a hook (`sidenote guard-bash`) holds the line for a user
//!   whose own settings allow every command.
//!
//! The logic here takes a `Store` and paths, not an `AppHandle`, so the tests
//! drive it with a temporary store and a script standing in for `claude`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sidenote_core::{SidenoteError, Store};
use tauri::{AppHandle, Emitter};

use crate::state::AppState;

/// Runs across all documents at once. A run is a whole Claude Code process;
/// three is a busy review, and more would only contend for the same account.
pub const MAX_PARALLEL: usize = 3;

/// How long one run may take. A two-comment turn measured 7 to 22 seconds;
/// three minutes is a hang, not a slow answer.
const RUN_TIMEOUT: Duration = Duration::from_secs(180);

/// Passes over one document before giving up. Each pass answers the comments
/// that arrived during the last; a user cannot type fast enough to need five,
/// so reaching it means something is feeding the loop.
const MAX_PASSES: usize = 5;

/// What the user chose in Settings. Held in memory: the UI keeps the durable
/// copy and sends it at startup and on every change.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub enabled: bool,
    /// A Claude Code model alias or name. `None` leaves Claude Code's default.
    #[serde(default)]
    pub model: Option<String>,
    /// `low`, `medium`, `high`. `None` leaves Claude Code's default.
    #[serde(default)]
    pub effort: Option<String>,
    /// Where `claude` is, when the search below would not find it.
    #[serde(default)]
    pub claude_path: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            model: None,
            effort: Some("low".into()),
            claude_path: None,
        }
    }
}

#[derive(Default)]
pub struct RunnerState {
    pub config: Config,
    /// Documents with a run in flight, by id.
    pub running: HashSet<String>,
    /// Documents that got another comment while their run was in flight.
    pub again: HashSet<String>,
    /// Why the last run for a document failed. Cleared when one starts.
    pub failed: HashMap<String, String>,
}

/// What the UI shows for one document.
#[derive(Debug, Clone, Serialize)]
pub struct RunStatus {
    pub doc: String,
    /// `idle`, `running` or `failed`.
    pub state: &'static str,
    pub error: Option<String>,
    /// Background answers are switched on.
    pub enabled: bool,
}

pub fn status(state: &AppState, doc_id: &str) -> RunStatus {
    let r = state.runner.lock().unwrap();
    let (st, error) = if r.running.contains(doc_id) {
        ("running", None)
    } else if let Some(e) = r.failed.get(doc_id) {
        ("failed", Some(e.clone()))
    } else {
        ("idle", None)
    };
    RunStatus {
        doc: doc_id.to_string(),
        state: st,
        error,
        enabled: r.config.enabled,
    }
}

fn publish(app: &AppHandle, state: &AppState, doc_id: &str) {
    let _ = app.emit("runner-changed", status(state, doc_id));
}

/// Ask for the document's waiting comments to be answered in the background.
/// Returns false when background answers are off. A request made while a run
/// is in flight is remembered, not started twice.
pub fn request(app: &AppHandle, state: &Arc<AppState>, doc_id: &str) -> bool {
    {
        let mut r = state.runner.lock().unwrap();
        if !r.config.enabled {
            return false;
        }
        if r.running.contains(doc_id) {
            r.again.insert(doc_id.to_string());
            return true;
        }
        r.running.insert(doc_id.to_string());
        r.failed.remove(doc_id);
    }
    publish(app, state, doc_id);

    let app = app.clone();
    let state = state.clone();
    let doc_id = doc_id.to_string();
    tauri::async_runtime::spawn(async move {
        let result = drive(&state, &doc_id).await;
        // `drive` took the document out of `running` itself when it ended
        // well, in the same step that found no further request. Doing it
        // here instead left a gap in which a request was recorded and then
        // thrown away.
        if let Err(e) = &result {
            log::warn!("runner: {doc_id}: {e}");
            let mut r = state.runner.lock().unwrap();
            r.running.remove(&doc_id);
            r.again.remove(&doc_id);
            r.failed.insert(doc_id.clone(), e.clone());
        }
        // A run that failed before its turn began (Claude Code missing, the
        // document locked) never reached the `turn end` that clears the 👀.
        // Left alone, the card would show a reply on its way for ever, beside
        // the message saying there is none.
        if result.is_err() {
            if let Err(e) = state.store.clear_working(&doc_id) {
                log::warn!("runner: cannot clear marks on {doc_id}: {e}");
            }
        }
        // The owner's session may have connected while this ran. Its socket
        // was told nothing about this document then (see `ws::replay_pending`),
        // so whatever still waits is handed to it now, and it is the one that
        // answers: an error here would only offer a Retry that must not run.
        if crate::ws::replay_doc(&state, &doc_id) > 0 {
            state.runner.lock().unwrap().failed.remove(&doc_id);
        }
        publish(&app, &state, &doc_id);
    });
    true
}

/// Is a run in flight for this document?
pub fn is_running(state: &AppState, doc_id: &str) -> bool {
    state.runner.lock().unwrap().running.contains(doc_id)
}

/// Forget a document's last failure, when something else has taken the
/// comments on: a live session, or the user turning background answers off.
pub fn forget_failure(app: &AppHandle, state: &AppState, doc_id: &str) {
    if state.runner.lock().unwrap().failed.remove(doc_id).is_some() {
        publish(app, state, doc_id);
    }
}

/// Background answers were turned off: the errors on screen offer a Retry
/// that would do nothing.
pub fn forget_all_failures(app: &AppHandle, state: &AppState) {
    let ids: Vec<String> = state.runner.lock().unwrap().failed.drain().map(|(k, _)| k).collect();
    for id in ids {
        publish(app, state, &id);
    }
}

/// Process ids of the `claude` children in flight. The app's exit does not
/// drop the tasks that own them, so `kill_on_drop` never fires there.
static CHILDREN: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// End every background run. Called as the app exits: a run left alive would
/// post replies after its marks were cleared, with no `turn end` to follow.
pub fn kill_children() {
    let pids: Vec<u32> = CHILDREN.lock().unwrap().drain(..).collect();
    for pid in pids {
        let _ = std::process::Command::new("/bin/kill").arg(pid.to_string()).status();
    }
}

fn finish(state: &AppState, doc_id: &str) {
    let mut r = state.runner.lock().unwrap();
    r.running.remove(doc_id);
    r.again.remove(doc_id);
}

/// Is this session connected to the app right now?
fn connected(state: &AppState, session: &str) -> bool {
    state
        .hub
        .lock()
        .unwrap()
        .clients
        .values()
        .any(|c| c.session.as_deref() == Some(session))
}

async fn drive(state: &Arc<AppState>, doc_id: &str) -> Result<(), String> {
    for _ in 0..MAX_PASSES {
        let _permit = state
            .run_slots
            .acquire()
            .await
            .map_err(|_| "the app is shutting down".to_string())?;
        let config = state.runner.lock().unwrap().config.clone();

        // The owner may have come back while this waited for a slot. Its
        // socket replayed the waiting comments when it connected, so they are
        // in its hands and a second answer here would be the fork described
        // at the top of this file.
        let doc = state.store.doc_by_id(doc_id).map_err(|e| e.to_string())?;
        if let Some(owner) = doc.owner_session.as_deref() {
            if connected(state, owner) {
                finish(state, doc_id);
                return Ok(());
            }
        }

        let claude = find_claude_bounded(&config).await.ok_or_else(|| {
            "Claude Code was not found. Set its path in Settings.".to_string()
        })?;
        let more = answer_once(&state.store, &config, doc_id, &claude, &cli_dir()).await?;
        // One step, under one lock: either another request is on record and
        // this goes round again, or the document stops being `running`. A
        // request can then never land between the two and be lost.
        let mut r = state.runner.lock().unwrap();
        let again = r.again.remove(doc_id);
        if !more && !again {
            r.running.remove(doc_id);
            return Ok(());
        }
    }
    Err("Comments kept arriving faster than they were answered. Try again.".to_string())
}

/// The folder holding the `sidenote` CLI that ships with this app: the
/// sidecar sits beside the app's own binary, in a bundle and in a dev build
/// alike. A background run gets it first on its `PATH`, so the CLI it calls is
/// the one this app was built with and dials this app's port.
pub fn cli_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("/usr/local/bin"))
}

/// Find the `claude` program. An app started from Finder has none of the
/// shell's `PATH`, so the usual places are tried by name before asking a
/// login shell, which is slow and is the last resort.
/// `find_claude` off the async runtime, and not for ever: its last resort is
/// a login shell, and a profile that hangs would hold a run at "running".
pub async fn find_claude_bounded(config: &Config) -> Option<PathBuf> {
    let config = config.clone();
    let found = tokio::task::spawn_blocking(move || find_claude(&config));
    match tokio::time::timeout(Duration::from_secs(8), found).await {
        Ok(Ok(p)) => p,
        _ => None,
    }
}

pub fn find_claude(config: &Config) -> Option<PathBuf> {
    let explicit = config
        .claude_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(expand_home);
    if let Some(p) = explicit {
        return p.is_file().then_some(p);
    }
    if let Some(p) = std::env::var_os("SIDENOTE_CLAUDE_BIN").map(PathBuf::from) {
        if p.is_file() {
            return Some(p);
        }
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let candidates = [
        home.join(".local/bin/claude"),
        home.join(".claude/local/claude"),
        PathBuf::from("/opt/homebrew/bin/claude"),
        PathBuf::from("/usr/local/bin/claude"),
    ];
    if let Some(p) = candidates.into_iter().find(|p| p.is_file()) {
        return Some(p);
    }
    let out = std::process::Command::new("/bin/zsh")
        .args(["-lc", "command -v claude"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let line = String::from_utf8_lossy(&out.stdout)
        .lines()
        .last()
        .unwrap_or("")
        .trim()
        .to_string();
    let p = PathBuf::from(line);
    (p.is_absolute() && p.is_file()).then_some(p)
}

fn expand_home(s: &str) -> PathBuf {
    match s.strip_prefix("~/") {
        Some(rest) => std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join(rest),
        None => PathBuf::from(s),
    }
}

/// A session id Claude Code accepts for `--session-id`: a version 4 UUID.
fn new_session_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// A session a background run can resume. `local` is what the CLI records for
/// a shell with no session id: there is nothing behind it to resume.
fn resumable(owner: Option<&str>) -> Option<&str> {
    owner.filter(|o| !o.is_empty() && *o != "local")
}

/// One pass: answer the comments waiting on a document. `Ok(true)` means more
/// arrived during the pass and another is due.
pub async fn answer_once(
    store: &Store,
    config: &Config,
    doc_id: &str,
    claude: &Path,
    cli_dir: &Path,
) -> Result<bool, String> {
    let doc = store.doc_by_id(doc_id).map_err(|e| e.to_string())?;
    let path = PathBuf::from(&doc.path);
    let waiting = waiting_now(store, &path)?;
    if waiting.is_empty() {
        return Ok(false);
    }

    let (session, resume) = match resumable(doc.owner_session.as_deref()) {
        Some(owner) => (owner.to_string(), true),
        None => (new_session_id(), false),
    };
    match one_turn(store, config, &path, &session, resume, claude, cli_dir, &waiting).await {
        Err(TurnError::SessionGone) => {
            // Claude Code no longer has the owner's session (its history was
            // cleared, or it came from another machine). The document still
            // deserves an answer, so start again with a new session, which
            // takes the document over.
            let fresh = new_session_id();
            one_turn(store, config, &path, &fresh, false, claude, cli_dir, &waiting)
                .await
                .map_err(TurnError::into_message)
        }
        other => other.map_err(TurnError::into_message),
    }
}

/// A thread awaiting Claude, and how many messages it holds. The count tells
/// a comment that was skipped from one the user has since added to.
type Waiting = (String, usize);

fn waiting_now(store: &Store, path: &Path) -> Result<Vec<Waiting>, String> {
    Ok(store
        .threads(path, false)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|t| t.awaits_claude())
        .map(|t| (t.id, t.messages.len()))
        .collect())
}

enum TurnError {
    /// `--resume` named a session Claude Code does not have.
    SessionGone,
    Other(String),
}

impl TurnError {
    fn into_message(self) -> String {
        match self {
            TurnError::SessionGone => "Claude Code no longer has this document's session.".into(),
            TurnError::Other(s) => s,
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn one_turn(
    store: &Store,
    config: &Config,
    path: &Path,
    session: &str,
    resume: bool,
    claude: &Path,
    cli_dir: &Path,
    waiting: &[Waiting],
) -> Result<bool, TurnError> {
    let other = |e: SidenoteError| TurnError::Other(begin_message(&e));
    let ids: Vec<String> = waiting.iter().map(|(id, _)| id.clone()).collect();
    store.ack(path, &ids).map_err(other)?;
    let begin = store.turn_begin(path, session, Duration::ZERO).map_err(other)?;
    let doc_dir = path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("/"));

    // A resumed session goes back to the folder it worked in, so relative
    // paths in its history still mean what they did. A new one starts beside
    // the document, and that becomes its folder for the next resume.
    let cwd = match begin.doc.owner_cwd.as_deref().map(PathBuf::from) {
        Some(dir) if resume && dir.is_dir() => dir,
        _ => {
            let _ = store.note_owner_cwd(&begin.doc.id, session, &doc_dir);
            doc_dir.clone()
        }
    };

    let prompt = format!(
        "{}\n\n---\n\n{}",
        sidenote_core::BACKGROUND_BRIEF.trim(),
        sidenote_core::report::turn_begin(&begin)
    );
    let launched = launch(config, claude, cli_dir, &cwd, path, session, resume, &prompt).await;

    // The turn ends whatever Claude did: the threads must stop showing as in
    // hand, and a snapshot is due if the text moved.
    let ended = store.turn_end(path, session);

    launched?;
    ended.map_err(|e| TurnError::Other(e.to_string()))?;

    // What still waits, sorted into two kinds. A thread that has changed since
    // the turn began (a new comment, or a new message on an old one) arrived
    // during the run and is the next pass's work. A thread that waits exactly
    // as it did was given to Claude and skipped: say so, rather than loop on
    // it or leave a card that looks answered.
    //
    // `turn end` reports new messages too, but by timestamp, and those are
    // whole seconds: a comment made in the second the turn began counts as
    // new there, which would send a skipped comment round again and again.
    let after = waiting_now(store, path).map_err(TurnError::Other)?;
    let arrived = after.iter().any(|w| !waiting.contains(w));
    let missed = after.iter().filter(|w| waiting.contains(w)).count();
    if missed > 0 && !arrived {
        return Err(TurnError::Other(format!(
            "Claude finished without answering {missed} comment{}.",
            if missed == 1 { "" } else { "s" }
        )));
    }
    Ok(arrived)
}

/// `turn begin` refusals, in words for a card rather than for a session.
fn begin_message(e: &SidenoteError) -> String {
    match e {
        SidenoteError::Locked { .. } => "A Claude Code session is editing this document. Try again when it has finished.".into(),
        SidenoteError::OwnerConnected { .. } => "This document's Claude Code session is open and will answer.".into(),
        other => other.to_string(),
    }
}

/// Variables a Claude Code session exports to its children. The app may have
/// been started from inside one (a dev build always is), and a run that
/// inherits them believes it is a child of that session.
const SESSION_ENV: &[&str] = &[
    "CLAUDECODE",
    "CLAUDE_PID",
    "CLAUDE_EFFORT",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_CODE_BRIDGE_SESSION_ID",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_STARTER_READS_FOLDER_SETTINGS",
    "CLAUDE_CODE_MAX_WEB_SEARCHES_PER_SESSION",
];

#[allow(clippy::too_many_arguments)]
async fn launch(
    config: &Config,
    claude: &Path,
    cli_dir: &Path,
    cwd: &Path,
    doc: &Path,
    session: &str,
    resume: bool,
    prompt: &str,
) -> Result<(), TurnError> {
    let guard = format!("'{}' guard-bash", cli_dir.join("sidenote").display());
    let settings = serde_json::json!({
        "hooks": {
            "PreToolUse": [{
                "matcher": "Bash",
                "hooks": [{ "type": "command", "command": guard }],
            }],
        },
    })
    .to_string();

    let mut cmd = tokio::process::Command::new(claude);
    cmd.arg("-p").arg(prompt);
    cmd.arg(if resume { "--resume" } else { "--session-id" }).arg(session);
    cmd.args(["--tools", "Bash,Read,Grep,Glob"]);
    cmd.args(["--allowedTools", "Read", "Grep", "Glob", "Bash(sidenote:*)"]);
    cmd.arg("--strict-mcp-config");
    cmd.args(["--output-format", "json"]);
    cmd.arg("--settings").arg(settings);
    let doc_dir = doc.parent().unwrap_or(Path::new("/"));
    if cwd != doc_dir {
        cmd.arg("--add-dir").arg(doc_dir);
    }
    if let Some(m) = config.model.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
        cmd.arg("--model").arg(m);
    }
    if let Some(e) = config.effort.as_deref().map(str::trim).filter(|e| !e.is_empty()) {
        cmd.arg("--effort").arg(e);
    }

    let inherited = std::env::var("PATH").unwrap_or_default();
    cmd.env(
        "PATH",
        format!(
            "{}:{}:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin",
            cli_dir.display(),
            inherited
        ),
    );
    for key in SESSION_ENV {
        cmd.env_remove(key);
    }
    // The guard hook reads this to hold the run to its own document.
    cmd.env("SIDENOTE_RUN_DOC", doc);
    cmd.current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let child = cmd
        .spawn()
        .map_err(|e| TurnError::Other(format!("Claude Code could not be started: {e}")))?;
    let pid = child.id();
    if let Some(pid) = pid {
        CHILDREN.lock().unwrap().push(pid);
    }
    let waited = tokio::time::timeout(RUN_TIMEOUT, child.wait_with_output()).await;
    if let Some(pid) = pid {
        CHILDREN.lock().unwrap().retain(|p| *p != pid);
    }
    let out = match waited {
        Ok(Ok(out)) => out,
        Ok(Err(e)) => return Err(TurnError::Other(format!("Claude Code stopped: {e}"))),
        // Dropping the future drops the child, and `kill_on_drop` ends it.
        Err(_) => return Err(TurnError::Other("No answer after 3 minutes.".into())),
    };
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    read_outcome(out.status.success(), &stdout, &stderr)
}

/// Turn what `claude -p --output-format json` printed into an outcome.
fn read_outcome(success: bool, stdout: &str, stderr: &str) -> Result<(), TurnError> {
    let json = stdout
        .lines()
        .rev()
        .find_map(|l| serde_json::from_str::<serde_json::Value>(l.trim()).ok());
    let result_text = json
        .as_ref()
        .and_then(|v| v.get("result"))
        .and_then(|r| r.as_str())
        .unwrap_or("")
        .to_string();
    let is_error = json
        .as_ref()
        .and_then(|v| v.get("is_error"))
        .and_then(|b| b.as_bool())
        .unwrap_or(false);
    if success && !is_error {
        return Ok(());
    }
    let all = format!("{result_text}\n{stderr}\n{stdout}");
    let lower = all.to_lowercase();
    if lower.contains("no conversation found") {
        return Err(TurnError::SessionGone);
    }
    if lower.contains("/login") || lower.contains("not logged in") || lower.contains("invalid api key") {
        return Err(TurnError::Other(
            "Claude Code is not signed in. Run `claude` in a terminal once, then try again.".into(),
        ));
    }
    let first = [result_text.as_str(), stderr]
        .iter()
        .flat_map(|s| s.lines())
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("Claude Code stopped with an error.");
    Err(TurnError::Other(first.chars().take(200).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sidenote_core::{Author, Selector};
    use std::os::unix::fs::PermissionsExt;

    struct Fixture {
        _dir: tempdir::Dir,
        store: Store,
        doc: PathBuf,
        id: String,
        bin: PathBuf,
        log: PathBuf,
    }

    /// A tiny temp-dir helper, so the test needs no extra crate.
    mod tempdir {
        use std::path::{Path, PathBuf};
        pub struct Dir(PathBuf);
        impl Dir {
            pub fn new(tag: &str) -> Dir {
                let p = std::env::temp_dir().join(format!(
                    "sidenote-runner-{tag}-{}-{}",
                    std::process::id(),
                    uuid::Uuid::new_v4()
                ));
                std::fs::create_dir_all(&p).unwrap();
                Dir(p)
            }
            pub fn path(&self) -> &Path {
                &self.0
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }

    /// What the stand-in does to answer: the reply a real run would leave
    /// with `sidenote reply`, written the way the store would write it.
    /// `{THREADS}` is the document's `threads.json`.
    const REPLY: &str = r#"python3 - '{THREADS}' <<'PY'
import json, sys, time
p = sys.argv[1]
t = json.load(open(p))
t["threads"][0]["messages"].append({"author": "claude", "at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "body": "Yes."})
json.dump(t, open(p, "w"))
PY
echo '{"is_error": false, "result": "done"}'"#;

    /// A store with one document and one waiting comment, and a script that
    /// stands in for `claude`. The script logs its arguments, then runs
    /// `body`.
    fn fixture(tag: &str, owner: Option<&str>, body: &str) -> Fixture {
        let dir = tempdir::Dir::new(tag);
        let store = Store::at(dir.path().join("home")).unwrap();
        let doc = dir.path().join("doc.md");
        std::fs::write(&doc, "# Title\n\nThe tea is hot.\n").unwrap();
        let (entry, _) = store.register(&doc, owner).unwrap();
        store
            .create_thread(
                &entry.id,
                Selector {
                    exact: "hot".into(),
                    prefix: "The tea is ".into(),
                    suffix: ".".into(),
                    start: None,
                },
                "Is it?",
            )
            .unwrap();
        let log = dir.path().join("args.log");
        let bin = dir.path().join("claude");
        let body = body.replace("{THREADS}", &store.threads_path(&entry.id).to_string_lossy());
        let script = format!("#!/bin/sh\necho \"$@\" >> '{}'\n{}\n", log.display(), body);
        std::fs::write(&bin, script).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        Fixture {
            id: entry.id,
            _dir: dir,
            store,
            doc,
            bin,
            log,
        }
    }

    impl Fixture {
        async fn run(&self) -> Result<bool, String> {
            answer_once(&self.store, &Config::default(), &self.id, &self.bin, Path::new("/nonexistent")).await
        }
        fn last_author(&self) -> Author {
            let t = &self.store.threads(&self.doc, true).unwrap()[0];
            t.messages.last().unwrap().author
        }
        fn log(&self) -> String {
            std::fs::read_to_string(&self.log).unwrap_or_default()
        }
    }

    #[tokio::test]
    async fn an_unowned_document_gets_a_new_session_that_becomes_its_owner() {
        let f = fixture("fresh", None, REPLY);
        assert_eq!(f.run().await, Ok(false));
        assert_eq!(f.last_author(), Author::Claude);
        let log = f.log();
        assert!(log.contains("--session-id"), "{log}");
        assert!(!log.contains("--resume"), "{log}");
        assert!(log.contains("--tools Bash,Read,Grep,Glob"), "{log}");
        assert!(log.contains("guard-bash"), "{log}");
        let doc = f.store.doc_by_id(&f.id).unwrap();
        let owner = doc.owner_session.unwrap();
        assert!(log.contains(&owner), "the new session owns the document");
        assert_eq!(doc.owner_cwd.as_deref(), Path::new(&doc.path).parent().and_then(|p| p.to_str()));
        // Nothing is left looking as if it were still in hand.
        assert!(f.store.threads(&f.doc, true).unwrap().iter().all(|t| !t.working));
    }

    #[tokio::test]
    async fn an_owned_document_resumes_its_owner() {
        let f = fixture("resume", Some("11111111-1111-4111-8111-111111111111"), REPLY);
        assert_eq!(f.run().await, Ok(false));
        let log = f.log();
        assert!(log.contains("--resume 11111111-1111-4111-8111-111111111111"), "{log}");
        assert_eq!(
            f.store.doc_by_id(&f.id).unwrap().owner_session.as_deref(),
            Some("11111111-1111-4111-8111-111111111111")
        );
    }

    #[tokio::test]
    async fn a_shell_owner_is_not_resumed() {
        let f = fixture("local", Some("local"), REPLY);
        assert_eq!(f.run().await, Ok(false));
        assert!(f.log().contains("--session-id"));
    }

    #[tokio::test]
    async fn a_lost_session_falls_back_to_a_new_one() {
        let body = format!(
            "case \"$*\" in *--resume*) echo \"No conversation found with session ID: x\" >&2; exit 1;; esac\n{REPLY}"
        );
        let f = fixture("gone", Some("22222222-2222-4222-8222-222222222222"), &body);
        assert_eq!(f.run().await, Ok(false));
        assert_eq!(f.last_author(), Author::Claude);
        let log = f.log();
        assert!(log.contains("--resume") && log.contains("--session-id"), "{log}");
        assert_ne!(
            f.store.doc_by_id(&f.id).unwrap().owner_session.as_deref(),
            Some("22222222-2222-4222-8222-222222222222")
        );
    }

    #[tokio::test]
    async fn a_failed_run_reports_why_and_leaves_nothing_in_hand() {
        let f = fixture("fail", None, r#"echo '{"is_error": true, "result": "Credit balance is too low"}'; exit 1"#);
        assert_eq!(f.run().await, Err("Credit balance is too low".to_string()));
        assert_eq!(f.last_author(), Author::User);
        assert!(f.store.threads(&f.doc, true).unwrap().iter().all(|t| !t.working));
        assert!(!f.store.read_state(&f.id).unwrap().busy);
    }

    #[tokio::test]
    async fn a_run_that_skips_a_comment_is_a_failure() {
        let f = fixture("skip", None, r#"echo '{"is_error": false, "result": "all done"}'"#);
        assert_eq!(
            f.run().await,
            Err("Claude finished without answering 1 comment.".to_string())
        );
    }

    #[tokio::test]
    async fn a_signed_out_claude_says_so() {
        let f = fixture("login", None, r#"echo "Invalid API key · Please run /login" ; exit 1"#);
        let e = f.run().await.unwrap_err();
        assert!(e.contains("not signed in"), "{e}");
    }

    #[tokio::test]
    async fn nothing_waiting_starts_nothing() {
        let f = fixture("idle", None, "exit 1");
        let threads = f.store.threads(&f.doc, true).unwrap();
        f.store
            .reply(&f.doc, "local", &threads[0].id, "Answered already.", false)
            .unwrap();
        assert_eq!(f.run().await, Ok(false));
        assert_eq!(f.log(), "");
    }

    #[test]
    fn claude_is_found_where_settings_say() {
        let f = fixture("find", None, "");
        let cfg = Config {
            claude_path: Some(f.bin.to_string_lossy().into_owned()),
            ..Config::default()
        };
        assert_eq!(find_claude(&cfg), Some(f.bin.clone()));
        let missing = Config {
            claude_path: Some("/nonexistent/claude".into()),
            ..Config::default()
        };
        assert_eq!(find_claude(&missing), None);
    }
}
