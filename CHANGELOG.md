# Release notes

## Unreleased

- Quitting Sidenote is now quiet. Claude Code is told that the app was closed on purpose, so it no longer treats it as a fault or tries to reconnect.

## 0.1.50 (2026-12-16)

- Comments now get an answer when no Claude Code session is open. Sidenote starts Claude Code in the background, and the reply and the edit arrive in the app as before.
- A document that no session ever opened can be reviewed too. Open any markdown file, comment, and Claude answers.
- When a background answer fails, the comment says why and has a Retry button. Settings has a new Background answers section to turn it off or to pick the model and effort.
- Suggesting mode now stays on. It used to switch itself off after Claude's first answer, so later edits went straight into the document.

## 0.1.49 (2026-12-03)

- Closing or opening a tab is quick again. Each one used to read the comments of every document you ever opened, which took a second or more on a Mac with a virus scanner.

## 0.1.48 (2026-11-26)

- The Claude Code skill now gives the right place for the `sidenote` command after a Homebrew install. It is shorter, and it tells Claude how to edit text inside a table.

## 0.1.47 (2026-11-13)

- Scrolling works again in a narrow window. In 0.1.46 the page would not scroll when the window was less than 760 points wide.

## 0.1.46 (2026-11-13)

- The window now narrows to 420 points, so Sidenote fits in a third of the screen beside a video call. In a narrow window the sidebar and the versions panel open over the document.

## 0.1.45 (2026-11-11)

- You can now comment on text inside a code block. Select the code and click the Comment button that appears, or press ⇧⌘M.
- Dragging a tab straight down into the page now starts the split every time. Before, the tab had to move sideways first.
- You can drag the tab you are reading down into the page too. It lands beside the tab you had open before it.

## 0.1.44 (2026-10-29)

- Show two documents side by side. Drag a tab down into the page to put it beside the one you are reading, or use New Document Beside (⌘D) to start a new one next to it.
- Drag a pane's title bar up into the tabs to give it a tab of its own again, or across to swap the two sides. Drag the line between them to resize.
- Show Next Tab Beside (⇧⌘D) joins the next tab into the split, and ⌥⌘← and ⌥⌘→ move between the two panes.
- Your open tabs, and any split, come back when you next open Sidenote.

## 0.1.43 (2026-10-21)

- Each suggested edit is now one card in the margin: the change, Accept and Reject, and Claude's reason, with a box to reply. Claude no longer leaves its reason on a second card beside it.
- Reply on a suggestion to ask Claude about it. Claude can answer there, or replace the suggestion with a new version on the same card.
- Accepting or rejecting a suggestion keeps its conversation. The card moves to the resolved comments and says what you decided.
- A comment that Claude answers with more than one suggested edit now offers Accept and Reject for each of them.

## 0.1.42 (2026-10-21)

- A suggested edit no longer shows up twice when the document is open in two windows. Documents that already have doubled suggestions tidy themselves up when you open them.
- A rewritten sentence now shows as the old version struck through followed by the new one, instead of the two mixed word by word. Small edits still show the changed words in place.
- Suggestions on neighbouring sentences are now easy to tell apart: each one starts with a thin bar.

## 0.1.41 (2026-10-21)

- Typing no longer comes out backwards, and lines no longer vanish while you write. This came in with 0.1.39.

## 0.1.40 (2026-10-21)

- Typing over the grey word completion that macOS offers no longer wipes the line you are writing. The editor no longer shows those completions.

## 0.1.39 (2026-10-18)

- Long documents with big tables open several times faster, and typing and scrolling in them no longer lag.
- A table taller than the window keeps its header row at the top while you scroll through it.

## 0.1.38 (2026-10-17)

- Full width, as in Notion: View > Full Width (⇧⌘F) or the arrows button in the toolbar widens a document to fill the window, so wide tables have room. Each document remembers its own setting, and the file is not changed.

## 0.1.37 (2026-10-16)

- A space left at the end of a line, typed or pasted, no longer shows up in the file as `&#x20;`.

## 0.1.36 (2026-10-14)

- An edit from Claude that starts with a list marker, a heading or a quote lands as words again. It no longer nests itself inside the list item it was meant to replace, leaving a blank line and the number twice.
- Text copied out of Sidenote in dark mode is no longer white when you paste it. It takes the colour of wherever it lands, and keeps its bold, italics, links, headings and lists.

## 0.1.35 (2026-10-08)

- A mermaid code block now renders as a diagram. The picture is shown by default, with a button to see or edit the source, and it follows the light and dark themes.
- You can comment and reply while Claude holds the document lock. The editor stays read-only, but the margin does not: select text and press ⌘⇧M, or use the Comment button in the lock capsule. Resolving waits for the lock to clear.
- A comment you were still writing when the text changed under it is closed instead of failing on send, and the toast offers to copy your words.

## 0.1.34 (2026-10-02)

- A table of contents sits to the left of the document and marks the section you are reading. Click a heading to jump to it. In a narrow window it folds into a rail you hover to open. Turn it off in View.
- Clicking a link no longer opens it inside Sidenote. Web and local server links open in your browser, and links to a heading scroll to it.
- In full screen, the sidebar button moves to the left edge.

## 0.1.33 (2026-09-23)

- After an update, a small note in the corner links to what changed. Settings has the full history.
- Tables with six or more columns scroll sideways instead of squeezing every column into the page.
- Dragging a column border now resizes just that column, so the table grows or shrinks. The right edge can be dragged too.
- Columns can no longer be made narrower than a short word.

## 0.1.32 (2026-09-22)

- Switch tabs with ⌘1 to ⌘9, and drag a tab to reorder it. Hold ⌘ to see each tab's number.
- The panel toggles move to ⇧⌘1 and ⇧⌘2. Versions no longer has a shortcut.
- YAML front matter now survives a round trip unchanged.
- The document no longer replays its opening animation each time you switch tabs.

## 0.1.31 (2026-09-18)

- Long inline code now wraps inside its table cell.

## 0.1.30 (2026-09-15)

- Updates now work after an Xcode update, without first accepting the Xcode licence.
- When an update fails, the alert now shows the reason Homebrew gave.

## 0.1.29 (2026-09-15)

- Footnote references show as small linked numbers. Click one to jump to its note.
- Hover over a footnote reference to preview its note in a card.
- Footnotes are now a compact numbered list. Click a number to go back to the text.
- Claude's edits no longer break footnote references.

## 0.1.28 (2026-09-07)

- Drag a table column boundary to resize the columns. Sidenote remembers the widths for each document.
- Rich text you copy now pastes into Outlook with the correct paragraph spacing.

## 0.1.27 (2026-09-04)

- New Document (⌘N) opens a blank page. Save (⌘S) asks where to put it.
- Sidenote now asks you to save unsaved pages before you close a window, quit or update.
- New Window moves to ⇧⌘N.

## 0.1.26 (2026-09-04)

- The Comment button is now clickable for selections near the right edge.
- Toggle the sidebar with a button in the tab bar, or with ⌘1.
- The sidebar heading no longer collides with the window buttons.
- The popovers on the session pill now close each other.

## 0.1.25 (2026-09-01)

- Finding a moved file no longer triggers macOS permission prompts for Music, Pictures or iCloud Drive.

## 0.1.24 (2026-08-26)

- Turn on suggesting mode to have Claude propose edits instead of making them.
- Accept or reject each suggestion in the margin. Removed words and new words show in different colours.
- ⌘Z now undoes in the document, and an undone accept brings its suggestion back.
- Rewriting a suggested passage removes the suggestion.

## 0.1.23 (2026-08-26)

- Find text in the document with ⌘F. Step through matches with Enter or ⌘G.

## 0.1.22 (2026-08-25)

- Reopen a closed tab in its old place with ⇧⌘T.
- Claude's edits now keep your cursor, scroll position and undo history.

## 0.1.21 (2026-08-24)

- Connect a session with Copy Connect Prompt (⇧⌘K), then paste the prompt into Claude Code.
- Sidenote no longer starts sessions in a terminal app itself.

## 0.1.20 (2026-08-23)

- Local images now show in the document, and their alt text survives a save.
- Remote images are blocked, so a document cannot tell anyone that you opened it.
- The Dock badge now counts unread comments on open documents only.
- Typing stays responsive while Claude works, and a failed autosave no longer loses your text.
- A second window now works fully, and menu items act on one window only.

## 0.1.19 (2026-08-22)

- Keep writing while Claude works. Claude now changes only the passage it edits.
- A comment card shows when Claude is working on it, and each edit flashes as it arrives.
- The Dock icon shows a badge for unread comment threads.
- Comments you leave while a session is away now reach it when it reconnects.
- Dropping a markdown file on the window opens it again.

## 0.1.18 (2026-08-21)

- Starting a new comment no longer scrolls the document.

## 0.1.17 (2026-08-21)

- Comments now sit in the margin beside their text, like in Google Docs.
- Reply to or resolve a comment from its card. A chip shows or hides resolved comments.
- Turn a block back into text or a heading from the selection toolbar, or with Backspace.
- A comment card shows when Claude has received it.

## 0.1.16 (2026-08-21)

- A one-time tip points to the session button the first time you open a document.

## 0.1.15 (2026-08-21)

- The first-run welcome now explains Sidenote before it asks to install anything.

## 0.1.14 (2026-08-21)

- Small fixes and internal improvements.

## 0.1.13 (2026-08-21)

- Sidenote now tells you when a new version is available and installs it through Homebrew.

## 0.1.12 (2026-08-21)

- Choose which app a Claude Code session starts in from the session button.

## 0.1.11 (2026-08-21)

- The title bar now matches the Claude app, with smaller tabs.

## 0.1.10 (2026-08-20)

- Drop a markdown file on the window to open it.

## 0.1.9 (2026-08-20)

- Settings now shows the installed version.
- The start screen has cleaner spacing, and long paths no longer show stray characters.

## 0.1.8 (2026-08-20)

- Documents now use a cleaner type scale and the system font by default. Inter is still available.
- Recent documents now show on the start screen. ⌘1 shows them in the sidebar.

## 0.1.7 (2026-08-20)

- Click a link to see it and open it in your browser, or ⌘-click to open it directly.

## 0.1.6 (2026-08-20)

- Links in a document now open in your browser. Links to local files are refused.
- Code blocks are now readable in light mode.
- The document lock now stops you typing while Claude writes.
- Code blocks and blockquotes now render cleanly.

## 0.1.4 (2026-08-20)

- Cycle through tabs with Ctrl+Tab.
- Scrolling and panels now work correctly with tabs.

## 0.1.3 (2026-08-20)

- Documents now open in tabs instead of separate windows.

## 0.1.2 (2026-08-20)

- The welcome sheet now lists only the steps you have not done yet.
- Sidenote now detects a command line tool installed by Homebrew.

## 0.1.1 (2026-08-20)

- A welcome sheet helps you set up Sidenote on first launch.
- Make Sidenote the default app for markdown files.
- Open Settings with ⌘, and compare versions of a document in the Versions panel.

## 0.1.0 (2026-08-20)

- Review markdown documents that Claude Code writes, in a WYSIWYG editor.
- Leave comments anchored to text. The original Claude Code session replies to them.
- Your markdown file stays clean. Sidenote keeps all review data in `~/.sidenote/`.
- The document locks while Claude writes, and each turn saves a version.
- Install the `sidenote` command and the Claude Code skill from the app.
