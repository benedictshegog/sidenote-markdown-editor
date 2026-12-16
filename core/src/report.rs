//! The plain-text reports a session reads: what `turn begin` found. The CLI
//! prints them and the app puts the same text in the prompt of a background
//! run, so a session sees one format whichever way the turn started.

use std::fmt::Write as _;

use crate::{Author, Thread, ThreadStatus, TurnBegin};

fn thread(out: &mut String, t: &Thread) {
    let status = match t.status {
        ThreadStatus::Open => "open",
        ThreadStatus::Resolved => "resolved",
        ThreadStatus::Orphaned => "orphaned (anchor text no longer found)",
    };
    let _ = writeln!(out, "--- thread {} [{}]", t.id, status);
    let _ = writeln!(out, "anchored text: {:?}", t.selector.exact);
    if !t.selector.prefix.is_empty() || !t.selector.suffix.is_empty() {
        let _ = writeln!(
            out,
            "context: ...{}[[{}]]{}...",
            t.selector.prefix, t.selector.exact, t.selector.suffix
        );
    }
    for m in &t.messages {
        let who = match m.author {
            Author::User => "user",
            Author::Claude => "claude",
        };
        let _ = writeln!(out, "[{} {}] {}", who, m.at, m.body);
    }
    out.push('\n');
}

/// The mode, and what it means for this turn. Printed wherever a session is
/// about to start editing, because it changes what `apply` does and therefore
/// how the replies should be worded.
pub fn suggesting(r: &TurnBegin) -> String {
    let mut out = String::new();
    if !r.suggesting && r.pending.is_empty() {
        return out;
    }
    if r.suggesting {
        out.push_str("suggesting mode is ON: `apply` proposes the edit and the user accepts or rejects it in the app. Write replies as proposals, and never mark one --done.\n");
    }
    if !r.pending.is_empty() {
        let _ = writeln!(
            out,
            "{} earlier suggestion(s) still await the user: {}. Do not propose them again.",
            r.pending.len(),
            r.pending.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(" ")
        );
    }
    out
}

/// What `sidenote turn begin` prints.
pub fn turn_begin(r: &TurnBegin) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "document: {} (id {})", r.doc.path, r.doc.id);
    if let Some(from) = &r.took_over_from {
        let _ = writeln!(out, "ownership taken over from session {from}");
    }
    out.push_str("not locked: run `sidenote lock` before editing the file; replies need no lock.\n");
    out.push_str(&suggesting(r));
    out.push('\n');
    if r.threads.is_empty() {
        out.push_str("no threads await a reply.\n\n");
    } else {
        let _ = writeln!(out, "{} thread(s) await a reply:\n", r.threads.len());
        for t in &r.threads {
            thread(&mut out, t);
            for s in r.pending.iter().filter(|s| s.thread.as_deref() == Some(t.id.as_str())) {
                let _ = writeln!(
                    out,
                    "pending suggestion {} on this thread: {:?} -> {:?}",
                    s.id,
                    s.old.chars().take(80).collect::<String>(),
                    s.new.chars().take(80).collect::<String>(),
                );
                let _ = writeln!(
                    out,
                    "  to revise it: `sidenote apply \"<doc>\" --thread {} --old <same old> --new <new version> --reply <why>` (replaces {}); to answer only: `sidenote reply \"<doc>\" {} <text>`",
                    t.id, s.id, t.id
                );
                out.push('\n');
            }
        }
    }
    match (&r.snapshot, r.diff.is_empty()) {
        (None, _) => out.push_str("no snapshot yet.\n"),
        (Some(s), true) => {
            let _ = writeln!(out, "no edits by the user since snapshot {s}.");
        }
        (Some(s), false) => {
            let _ = writeln!(out, "edits by the user since snapshot {s} (whitespace ignored):\n");
            out.push_str(&r.diff);
        }
    }
    out
}
