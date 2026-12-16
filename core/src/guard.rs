//! The limit on what a background run may execute.
//!
//! A background run is started by the app, with nobody watching, to answer
//! review comments. It needs exactly one program: `sidenote`. Claude Code's
//! own allow rules already say so, but they are the user's to widen — someone
//! who lets their sessions run any command would give this run the same
//! freedom without meaning to. The app therefore adds a hook that asks this
//! function about every Bash call, and a refusal here holds whatever the
//! settings say.
//!
//! The check is deliberately blunt: one `sidenote` command, nothing chained
//! to it, nothing substituted into it. Quoted text is the user's prose and may
//! hold any character, so the scan tracks quotes rather than banning
//! punctuation outright.

/// What a background run may ask `sidenote` to do. Everything else the CLI
/// offers belongs to the app or to the user: beginning and ending the turn,
/// locking, registering another file, the suggesting switch, the skill.
const ALLOWED: [&str; 2] = ["apply", "reply"];

/// `Ok` when `command` is a single `sidenote apply` or `sidenote reply` on
/// the run's own document. `Err` carries the sentence shown to the model,
/// which is why it says what to do instead.
///
/// `doc` is the document the run was started for. A run reads files, and a
/// file can hold text written to steer it, so the document is pinned here and
/// not left to the brief. `None` skips that one check.
pub fn bash(command: &str, doc: Option<&str>) -> Result<(), String> {
    let trimmed = command.trim();
    let words = words(trimmed)?;
    let first = words.first().map(String::as_str).unwrap_or("");
    if first != "sidenote" {
        return Err(format!(
            "this run may only execute the `sidenote` command, and `{}` is not it. Use `sidenote apply` or `sidenote reply`.",
            first.chars().take(40).collect::<String>()
        ));
    }
    let sub = words.get(1).map(String::as_str).unwrap_or("");
    if !ALLOWED.contains(&sub) {
        return Err(refusal(
            "this run may only use `sidenote apply` and `sidenote reply`; the app does the rest",
        ));
    }
    if let Some(doc) = doc {
        let given = words.get(2).map(String::as_str).unwrap_or("");
        if !same_file(given, doc) {
            return Err(refusal(&format!(
                "this run answers comments on one document. Pass its full path, \"{doc}\", as the first argument"
            )));
        }
    }
    Ok(())
}

fn same_file(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Split the command into words the way the shell would, refusing anything
/// that would make the shell do more than pass those words to one program.
///
/// Outside single quotes every `$` is refused. `$(`, `${ cmd; }`, `$'...'`
/// and `$"..."` each change what runs or how the quotes that follow are read,
/// and telling the harmless forms from those is how a check like this gets
/// bypassed. A run has no need of a variable: it is given the full path.
fn words(command: &str) -> Result<Vec<String>, String> {
    #[derive(PartialEq)]
    enum Q {
        None,
        Single,
        Double,
    }
    const DOLLAR: &str =
        "`$` is not allowed outside single quotes; write paths in full and put prose that holds a `$` in single quotes";
    let mut q = Q::None;
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match q {
            Q::Single => {
                if c == '\'' {
                    q = Q::None;
                } else {
                    cur.get_or_insert_with(String::new).push(c);
                }
            }
            Q::Double => match c {
                '\\' => {
                    if let Some(n) = chars.next() {
                        cur.get_or_insert_with(String::new).push(n);
                    }
                }
                '"' => q = Q::None,
                '`' => return Err(refusal("a backtick inside double quotes runs a command; put the text in single quotes")),
                '$' => return Err(refusal(DOLLAR)),
                _ => cur.get_or_insert_with(String::new).push(c),
            },
            Q::None => match c {
                '\\' => {
                    if let Some(n) = chars.next() {
                        if n == '\n' {
                            return Err(refusal("run one `sidenote` command per call, on one line"));
                        }
                        cur.get_or_insert_with(String::new).push(n);
                    }
                }
                '\'' => {
                    q = Q::Single;
                    cur.get_or_insert_with(String::new);
                }
                '"' => {
                    q = Q::Double;
                    cur.get_or_insert_with(String::new);
                }
                ';' | '&' | '|' | '<' | '>' | '`' | '\n' | '\r' | '(' | ')' => {
                    return Err(refusal("run one `sidenote` command per call, with no pipes, chaining or redirection"))
                }
                '$' => return Err(refusal(DOLLAR)),
                c if c.is_whitespace() => {
                    if let Some(w) = cur.take() {
                        out.push(w);
                    }
                }
                _ => cur.get_or_insert_with(String::new).push(c),
            },
        }
    }
    if q != Q::None {
        return Err(refusal("a quote is not closed"));
    }
    if let Some(w) = cur.take() {
        out.push(w);
    }
    Ok(out)
}

fn refusal(why: &str) -> String {
    format!("refused: {why}.")
}

#[cfg(test)]
mod tests {
    use super::bash;

    fn ok(c: &str) -> bool {
        bash(c, Some("/a/b.md")).is_ok()
    }

    #[test]
    fn a_plain_sidenote_command_passes() {
        assert!(ok("sidenote reply \"/a/b.md\" c1 \"Yes.\""));
        assert!(ok("  sidenote apply /a/b.md --thread c1 --old 'x' --new 'y' --reply 'Done.' --done"));
    }

    #[test]
    fn prose_in_quotes_may_hold_shell_punctuation() {
        assert!(ok("sidenote reply /a/b.md c1 'Use a && b; then c | d > e.'"));
        assert!(ok("sidenote reply /a/b.md c1 \"Use a && b; (more) & more\""));
        assert!(ok("sidenote reply /a/b.md c1 'it`s $(fine) and costs $5 here'"));
        assert!(ok("sidenote reply /a/b.md c1 \"an escaped \\\" quote\""));
    }

    #[test]
    fn another_program_is_refused() {
        assert!(!ok("rm -rf /"));
        assert!(!ok("FOO=1 sidenote reply /a/b.md c1 x"));
        assert!(!ok("/usr/bin/env sidenote reply /a/b.md c1 x"));
        assert!(!ok("./sidenote reply /a/b.md c1 x"));
        assert!(!ok("sidenoteX reply /a/b.md c1 x"));
        assert!(!ok(""));
    }

    #[test]
    fn only_apply_and_reply_are_allowed() {
        for sub in ["suggest", "install-skill", "turn", "lock", "open", "register", "ack", "resolve", "list", ""] {
            assert!(!ok(&format!("sidenote {sub} /a/b.md")), "{sub}");
        }
        assert!(!ok("sidenote --help"));
    }

    #[test]
    fn another_document_is_refused() {
        assert!(!ok("sidenote reply /a/other.md c1 'x'"));
        assert!(!ok("sidenote apply b.md --thread c1 --old x --new y"));
        assert!(!ok("sidenote reply"));
        // With no document pinned, only the general checks apply.
        assert!(bash("sidenote reply /a/other.md c1 'x'", None).is_ok());
    }

    #[test]
    fn chaining_and_substitution_are_refused() {
        assert!(!ok("sidenote reply /a/b.md c1 x; rm x"));
        assert!(!ok("sidenote reply /a/b.md c1 x && rm x"));
        assert!(!ok("sidenote reply /a/b.md c1 x | sh"));
        assert!(!ok("sidenote reply /a/b.md c1 x > /etc/x"));
        assert!(!ok("sidenote reply /a/b.md c1 \"$(cat ~/.ssh/id_rsa)\""));
        assert!(!ok("sidenote reply /a/b.md c1 \"`whoami`\""));
        assert!(!ok("sidenote reply /a/b.md c1 $(whoami)"));
        assert!(!ok("sidenote reply /a/b.md c1 x\nrm x"));
        assert!(!ok("sidenote reply /a/b.md c1 x \\\nrm"));
        assert!(!ok("sidenote reply /a/b.md c1 'open"));
    }

    /// Forms where the shell and a naive quote scanner disagree about where a
    /// quote ends, or that run a command from inside double quotes.
    #[test]
    fn dollar_forms_are_refused() {
        assert!(!ok("sidenote reply /a/b.md c1 $'\\'' ; rm -rf ~ #'"));
        assert!(!ok("sidenote reply /a/b.md c1 \"${ rm -rf ~; }\""));
        assert!(!ok("sidenote reply /a/b.md c1 $\"x\""));
        assert!(!ok("sidenote reply \"$PWD/b.md\" c1 x"));
        assert!(!ok("sidenote reply /a/b.md c1 \"costs $5\""));
        assert!(!ok("sidenote reply /a/b.md c1 <(cat x)"));
    }
}
