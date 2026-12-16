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

/// `Ok` when `command` is a single `sidenote` invocation. `Err` carries the
/// sentence shown to the model, which is why it says what to do instead.
pub fn bash(command: &str) -> Result<(), String> {
    let trimmed = command.trim();
    let first = trimmed.split_whitespace().next().unwrap_or("");
    if first != "sidenote" {
        return Err(format!(
            "this run may only execute the `sidenote` command, and `{}` is not it. Use `sidenote apply` or `sidenote reply`.",
            first.chars().take(40).collect::<String>()
        ));
    }
    #[derive(PartialEq)]
    enum Q {
        None,
        Single,
        Double,
    }
    let mut q = Q::None;
    let mut chars = trimmed.chars().peekable();
    while let Some(c) = chars.next() {
        match q {
            Q::Single => {
                if c == '\'' {
                    q = Q::None;
                }
            }
            Q::Double => match c {
                '\\' => {
                    chars.next();
                }
                '"' => q = Q::None,
                '`' => return Err(refusal("a backtick inside double quotes runs a command; put the text in single quotes")),
                '$' if chars.peek() == Some(&'(') => {
                    return Err(refusal("`$(` inside double quotes runs a command; put the text in single quotes"))
                }
                _ => {}
            },
            Q::None => match c {
                '\\' => {
                    chars.next();
                }
                '\'' => q = Q::Single,
                '"' => q = Q::Double,
                ';' | '&' | '|' | '<' | '>' | '`' | '\n' | '\r' => {
                    return Err(refusal("run one `sidenote` command per call, with no pipes, chaining or redirection"))
                }
                '$' if chars.peek() == Some(&'(') => {
                    return Err(refusal("command substitution is not allowed; pass the text as a quoted argument"))
                }
                _ => {}
            },
        }
    }
    if q != Q::None {
        return Err(refusal("a quote is not closed"));
    }
    Ok(())
}

fn refusal(why: &str) -> String {
    format!("refused: {why}.")
}

#[cfg(test)]
mod tests {
    use super::bash;

    #[test]
    fn a_plain_sidenote_command_passes() {
        assert!(bash("sidenote reply \"/a/b.md\" c1 \"Yes.\"").is_ok());
        assert!(bash("  sidenote apply /a/b.md --thread c1 --old 'x' --new 'y' --reply 'Done.' --done").is_ok());
    }

    #[test]
    fn prose_in_quotes_may_hold_shell_punctuation() {
        assert!(bash("sidenote reply d.md c1 'Use a && b; then c | d > e.'").is_ok());
        assert!(bash("sidenote reply d.md c1 \"Use a && b; costs $5 & more\"").is_ok());
        assert!(bash("sidenote reply d.md c1 'it`s $(fine) here'").is_ok());
        assert!(bash("sidenote reply \"$PWD/d.md\" c1 \"an escaped \\\" quote\"").is_ok());
    }

    #[test]
    fn another_program_is_refused() {
        assert!(bash("rm -rf /").is_err());
        assert!(bash("FOO=1 sidenote list").is_err());
        assert!(bash("/usr/bin/env sidenote list").is_err());
        assert!(bash("sidenoteX list").is_err());
        assert!(bash("").is_err());
    }

    #[test]
    fn chaining_and_substitution_are_refused() {
        assert!(bash("sidenote list; rm x").is_err());
        assert!(bash("sidenote list && rm x").is_err());
        assert!(bash("sidenote list | sh").is_err());
        assert!(bash("sidenote list > /etc/x").is_err());
        assert!(bash("sidenote reply d.md c1 \"$(cat ~/.ssh/id_rsa)\"").is_err());
        assert!(bash("sidenote reply d.md c1 \"`whoami`\"").is_err());
        assert!(bash("sidenote reply d.md c1 $(whoami)").is_err());
        assert!(bash("sidenote list\nrm x").is_err());
        assert!(bash("sidenote reply d.md c1 'open").is_err());
    }
}
