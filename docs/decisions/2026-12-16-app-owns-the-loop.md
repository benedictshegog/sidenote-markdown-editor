# Sidenote: the app owns the comment loop

Date: 2026-12-16

## Decisions

1. **A background answer is acceptable.** An answer does not have to come from a Claude Code session that the user can see. The app may start Claude Code itself, with no terminal.
2. **A file that no session ever touched is answered without a question.** The app starts a fresh background session for it. It does not ask first.

3. **Background runs use low effort by default.** A review comment is a small, bounded task. Settings can raise it and can pick the model.
4. **A background run may only run `sidenote`.** It gets Bash, Read, Grep and Glob, and a `PreToolUse` hook (`sidenote guard-bash`) refuses any Bash call that is not one plain `sidenote` command. `--allowedTools` alone does not restrict a run.
5. **A live session is never resumed in the background.** Resuming a session that is open in a terminal forks its transcript: the answer arrives, but the open session has no memory of it. So a connected owner gets the event, and only a document with no connected owner gets a background run.

## Why

The target experience is: a comment always gets an answer, and the user never thinks about sessions. The connect prompt and the listener dot work against that.

Tests on 2026-12-16 with Claude Code 2.1.348 showed that a background run answers in 5 to 20 seconds when the app does the bookkeeping (`ack`, `turn begin`, `turn end`) and Claude only runs `sidenote apply` or `sidenote reply`.

## What follows

- The app, not a session, decides how a comment gets its answer: a live owner session if one exists, a background run if not.
- Stage 1 (this change) is the background runner. The `sidenote-review` skill and the monitor keep working unchanged.
- Stage 2 replaces the hand-armed monitor with a plugin that watches by itself, installed from the app in one click.
- Stage 3 removes the connect prompt and the listener dot, after stage 2 has had a week of use.
- This does not replace `2026-08-21-mcp-vs-cli.md`. The CLI stays the protocol.
