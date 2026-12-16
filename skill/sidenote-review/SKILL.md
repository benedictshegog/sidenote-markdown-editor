---
name: sidenote-review
description: Put a markdown document up for review in the Sidenote Mac app and handle the comments that come back. Use when the user asks to "open this in Sidenote", "send this for review", "let me comment on this", "connect to <file> in Sidenote" (the prompt the app copies for a new session), when a Sidenote comment event arrives on the monitor (a JSON frame with "event": "comment" | "reply" | "resolve"), or when the user asks to re-arm or check the Sidenote listener. Claude Code only; the `sidenote` CLI does every deterministic step.
---
<!-- sidenote-skill-version: 15 -->

# Sidenote review

Sidenote is a Mac app that shows a markdown file in a WYSIWYG editor and lets the user comment on ranges of text. Comments reach this session through a WebSocket monitor. This session edits the file in place and replies in the threads. The `sidenote` CLI owns the review data (`~/.sidenote/`); never write anything under it by hand (`threads.json`, `state.json`, `index.json`). Never add marks, comments or frontmatter to the document: the file stays clean markdown.

CLI location: `sidenote` on the PATH. Homebrew links it at `/opt/homebrew/bin/sidenote`; the app's own installer links it at `/usr/local/bin/sidenote`. If `command -v sidenote` fails, use the binary inside the app bundle: `/Applications/Sidenote.app/Contents/MacOS/sidenote`. The app must be installed in `/Applications` for `--open` to work.

Exit codes of `sidenote`:

| Code | Meaning | What to do |
|---|---|---|
| 0 | ok | continue |
| 1 | error | read stderr, fix, retry once |
| 2 | not registered | `sidenote register <file.md>` |
| 3 | the document belongs to another session | end the turn, say so. Only its owner may write to it |
| 4 | new comments arrived during the turn (`turn end`) | go back to `turn begin` |
| 5 | the user pressed Unlock while this session held the lock | stop everything; tell the user its edits may be overwritten |
| 6 | `apply` could not find its `--old` text exactly once | the user changed that passage; re-read the file and redo the edit against what is there now |
| 7 | `apply` needs the document open in the Sidenote app, and it is not (app not running, or the tab closed) | `sidenote open "<doc>"`, then retry once; if it fails again, tell the user and use the `lock` + Edit tool path below |

**One document, one session.** Events go only to the owner, and only the owner may write: `lock`, `apply`, `reply`, `note`, `anchor` and `turn end` all exit 3 for anyone else, whether or not the owner is still running. `sidenote lock` also exits 3 when another session holds a fresh lock. Ownership is claimed in exactly two places: `register`, when the user connects a session, and `turn begin`, which inherits a document whose owner has gone. If a document belongs to a live session, say so and stop; do not go looking for another way in. `sidenote list` shows registered documents and which sessions are connected.

## Entry point A: put a document up for review

1. Write the markdown where it belongs (a repo plan, a Projects directory, the Desktop). Diagrams go in as Mermaid (see "Diagrams").
2. `sidenote register "<file.md>" --open`. This assigns an id, takes snapshot v001, records this session as owner and opens the app on the file.
3. Arm the monitor, once per session, if not already armed (see "Monitor").
4. End the turn. Tell the user, in one sentence, that the document is open in Sidenote and comments come straight here.

## Entry point C: connect this session to an existing document

The app's Document > Copy Connect Prompt (or a click on the grey listener dot) puts `Connect to "<path>" in Sidenote and handle its comments.` on the clipboard; the user pastes it into a new session.

1. `sidenote register "<path>"`. The document is already registered, so this only records this session as owner; comments now route here.
2. Arm the monitor (see "Monitor"). Register first: the app replays waiting comments to the owner the moment it connects, so ownership must be yours by then.
3. Comments left while no session was listening arrive as replayed frames. Handle them as in entry point B. `sidenote waiting "<path>"` names the threads still awaiting a reply if you want to check; `sidenote threads "<path>" --all` prints every thread as JSON when you need history.
4. End the turn with one line: connected, and how many threads await.

## Entry point B: handle an event

An event is a text frame from the monitor, JSON: `{"event":"comment","doc":"/abs/path.md","thread":"c12"}` (also `reply`, `resolve`). Several frames may arrive together; handle the document once.

A frame with `"replay": true` is a comment that arrived while this session was not connected. The app sends the backlog when the monitor connects, so a burst of them at the start of a session is normal. Handle them exactly like live frames: one `ack` naming every thread, then one turn.

The user is never locked out of the document while you work (only the `lock` fallback below makes the editor read-only), so the document can move under you.

0. `sidenote ack "<doc>" <thread> [<thread>…]` first, for every `comment` and `reply` frame, before reading or thinking about anything. From that moment until your reply clears it, the card shows 👀 and the thread's highlight is brightened, so the user knows the comment has reached you and which paragraphs to leave alone.
1. `sidenote turn begin "<doc>"`. This does not lock the document.
   - Exit 3: another session owns the document. End the turn with one line.
   - The output lists every thread whose last message is from the user (id, anchored text, context, messages) and a whitespace-insensitive diff of the user's own edits since the last snapshot. Read the diff: the user may have changed prose you are about to touch, and their edits win over the snapshot.
   - Threads it lists are also marked 👀 (for the polling fallback and for entry point C, where no ack ran).
2. Decide per thread whether the file needs an edit. Reply-only turns need no lock and no `apply`.
3. For each thread:
   - Read the anchored text and the user's message.
   - **If the comment asks for a change, use `sidenote apply`.** One call replaces the passage, re-points the thread at the new text and leaves the reply:

     ```sh
     sidenote apply "<doc>" --thread c12 \
       --old "<the exact text to replace>" \
       --new "<the replacement>" \
       --reply "<one or two sentences saying what changed>" --done
     ```

     Prefer it over the Edit tool. The app lands the edit inside its editor as one change, so the file is never rewritten under the user, no lock is taken, and their cursor, scroll and undo history survive; the passage flashes once to show them where it landed. It re-anchors for you, so the thread cannot be orphaned. It refuses an edit whose `--old` text is missing or appears more than once (exit 6), which is how you find out the user rewrote that passage while you were thinking. `--old` is matched against the text as the editor shows it, so give the words of the passage; inline markdown (backticks, `**`) in `--old` is stripped before matching, and line wraps do not matter. In a table each cell is its own block: a whole table row (pipes included) matches nothing and exits 6, so give the text of one cell. `--new -` reads the replacement from stdin when the text is long or awkward to quote. The document must be open in the app (exit 7 otherwise).
   - Keep edits surgical: the smallest edit that answers the comment, with no reformatting of untouched prose.
   - **In suggesting mode `apply` proposes rather than writes.** See "Suggesting mode".
   - For a change too large to express as one replacement (restructuring the whole document), fall back to the old path: `sidenote lock "<doc>"` once, the Edit tool, then `sidenote reply` and `sidenote anchor "<doc>" <thread> "<a short exact phrase from the new text>"`. Without the re-anchor, `turn end` orphans the thread. The lock covers the file, not the margin: the editor is read-only, but the user can still comment and reply, so a thread can land on a passage you are rewriting. `turn end` re-anchors it and exits 4; if your rewrite removed its words it is orphaned, so `sidenote anchor` it when you answer.
   - `sidenote reply "<doc>" <thread> "<one or two sentences>"` on its own answers a comment that needs no change. Never add `--done` to a reply-only answer. Replies are plain, with no greetings.
   - When you change a passage nobody commented on (a fix you noticed, a knock-on change), `sidenote apply` it without `--thread`, then leave a note: `sidenote note "<doc>" "<short exact phrase>" "<one sentence>"`. A note also works for a question to the user. Notes start with your message, so they do not come back to you. In suggesting mode the reason goes in `--reply` on the `apply`, not in a note.
   - Never resolve a thread. Resolving is the user's decision, made in the app after reading the reply; the CLI has no option for it. When no change is needed, say why in the reply and leave it at that.
4. `sidenote turn end "<doc>"`. It re-anchors every thread to the new text (a rewritten sentence orphans its thread; say so in the reply beforehand when you rewrite anchored text), writes a snapshot when the text changed, clears the lock.
   - Exit 4: new comments arrived while you worked. Go to step 1.
5. End the turn. No summary is needed beyond one line; the replies are in the app.

Exit 5 at any step: stop everything and tell the user.

A `resolve` event needs no reply. A `reply` event is handled like `comment`. A thread whose last message is Claude's is not served again by `turn begin` until the user writes in it.

## Monitor

Arm one persistent monitor per session. The subprotocol token carries this session's id so the app can route frames to the owner:

```
Monitor({
  ws: { url: "ws://127.0.0.1:47293", protocols: ["sidenote", "sid-<CLAUDE_CODE_SESSION_ID>"] },
  persistent: true,
  description: "Sidenote review comments"
})
```

Read `CLAUDE_CODE_SESSION_ID` from the environment (`echo $CLAUDE_CODE_SESSION_ID`) before arming; `sidenote` reads the same variable.

- **The listener ending is normal, not a fault.** The user quits Sidenote, the Mac sleeps, the monitor reaches its time limit. Nothing is lost: comments stay in the thread, and the app either replays them on the next connect or answers them itself in the background. Do not investigate, do not look at logs or processes, and do not ask the user why the app closed.
- A `{"event": "bye"}` frame, or a close with code 1000, means the user quit Sidenote. Do nothing and say nothing about it. Do not re-arm. Arm again the next time you put a document up, handle a Sidenote request, or the user asks.
- Any other close (code 1006, a monitor that expired): re-arm once, without comment. If the connection is refused, the app is closed; treat that as a quit. Do not retry in a loop and do not fall back to polling.
- If you are in the middle of a turn when the socket closes, finish the turn as usual. `apply` exits 7 when the app is gone; the table above says what to do.
- When you next write to the user for another reason, one short clause is enough if it matters ("Sidenote is closed, so I will pick up comments when it is open again"). It never needs a message of its own.
- Two monitors on one session deliver duplicates. Harmless: `turn begin` returns only threads awaiting a reply, so the second pass is a no-op.
- If the app is not running when you first arm, the connection is refused. Say so once, in passing, and arm again when the user opens the app or asks.

## Suggesting mode

The user can put a document in suggesting mode, as in a word processor. While it is on, `sidenote apply` records the edit instead of making it: the file does not change, the proposal appears in the document with the old words struck through and the new ones beside them, and the user accepts or rejects it. Nothing is written, so `apply` takes no lock and the user is never read-only. Nothing else about the turn changes.

`turn begin` and `lock` say so at the top of their output and print the suggestions still waiting. `sidenote suggest "<doc>"` shows the mode and what is pending at any time. The user turns the mode on and off in the app; do not set it for them.

- **Use `apply` exactly as before.** One call per change, `--old` and `--new`, same exactly-once rule. It exits 0 and says `suggested s1 … (not applied)`. That is success, not a failure to retry.
- **Put the reason in `--reply` on the `apply`, never in a separate `note`.** Each suggestion is one card in the margin: the change, Accept and Reject, and a thread whose first message is the `--reply`. A `note` makes a second, disconnected card.

  ```sh
  sidenote apply "<doc>" --old "<exact text>" --new "<replacement>" \
    --reply "<one sentence: why this change>"
  ```

  With no `--thread`, the reply starts the suggestion's own thread and the output names it (`its thread is c7`). With `--thread c12` (answering a comment), the suggestion rides on that comment's card and the reply goes in its thread.
- **The user can reply on the suggestion.** That arrives as an ordinary `reply` event for the suggestion's thread id (`c7`), and `turn begin` lists it with the suggestion still pending on it. Answer with `sidenote reply "<doc>" c7 "…"`. To revise the proposal, `apply` again with `--thread c7`, the same `--old`, the new `--new` and a `--reply`: the new version replaces the pending one on the same card. A suggestion id works wherever a thread id does (`sidenote reply "<doc>" s3 "…"`).
- **Accepting or rejecting resolves the thread.** The thread and its messages are kept, with the outcome recorded; no event is sent. A thread that comes back to you later starts from there.
- **Never work around it.** Do not use the Edit tool, do not `lock` and write the file yourself, and do not repeat the edit because the file "did not change". The user asked to approve changes first; a direct edit takes that decision away from them. For a restructuring too large to express as replacements, say so and ask them to turn the mode off.
- **Word replies as proposals.** "Suggested naming the hold", not "named the hold". The change has not happened yet.
- **Never `--done`.** The check mark means the file was changed for that comment. The CLI drops the flag in this mode; do not try to set it another way. The user's accept finishes the job, and their resolve closes the thread.
- **Do not propose the same thing twice.** `turn begin` lists what is already pending. A suggestion still in the margin is not one the user has missed.
- **A suggestion that disappears has been answered.** Either the user rejected it, or they rewrote that passage themselves, which drops it. Do not re-propose it; ask, or leave it.

Exits work as they do otherwise. The app checks `--old` against the text it shows before it stores anything, so an edit against a passage the user has already rewritten exits 6 at once and never waits in the margin. Exit 7 still means the document is not open in the app; this mode needs the app, because the app is where the user decides.

## Diagrams

The app renders a ```` ```mermaid ```` fence as a diagram: flowcharts, sequence, state and class diagrams, Gantt charts. The reader sees the picture; a button in the block's header shows the source. Use one where a picture explains structure better than prose would: a pipeline, a state machine, who calls whom.

- The diagram is plain Mermaid text in the file. No image files, no SVG. It diffs, snapshots and re-anchors like any other paragraph.
- Comments can land on the source. The `exact` text in a comment event may be a Mermaid line; answer it by editing that line with `sidenote apply`, as for prose.
- **Design for the column.** The document is about 600px wide. A wider picture is shrunk to fit, down to 80 percent; past that it keeps its size and scrolls sideways. Neither reads well, so build narrow: flowcharts top-down (`flowchart TD`), never more than three or four shapes side by side; sequence diagrams with at most four participants; labels of one to four words, with `<br/>` to break a longer one onto two lines. Prefer two small diagrams with a sentence between them over one large one.
- Keep the source short and the labels plain. A diagram that needs a legend is two diagrams.
- No styling in the source (`style`, `classDef`, `linkStyle`, `%%{init}%%`, `theme`). The app colours the picture to match its light and dark themes and the reader's typeface; a styled diagram breaks in one of them.
- Mermaid runs with its strict security level: no click handlers, no HTML in labels, no remote images or icons. A syntax error shows in the block with the first error line; fix the source rather than falling back to a code block.
