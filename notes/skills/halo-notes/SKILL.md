---
name: halo-notes
description: Read, search, edit and organize the user's Halo notes notes library (documents, Markdown notes, boards, databases — 数据库) with the `halo-note --cli` command line tool. Use it whenever a task touches the user's notes or knowledge base — "my notes", "my library", "Halo notes", 笔记, 笔记库, 文档库, 知识库, 周报, 会议纪要, 待办, 数据库 — to find or summarize something in them, write a new note, update or reorganize existing ones, collect todos, query or fill a data table, draw a diagram on a board, or read, answer and resolve the comments the user left on a document (评论, 批注, "address my comments", "处理批注"). Edit the library through `halo-note --cli`, not by writing its files directly.
---

# Halo notes: the user's notes library

Halo notes keeps notes as plain files in the folders the user opened in it:
`.xml` documents, `.md` notes, `.excalidraw` boards and `.sqlite` 数据库. The
user edits them in the app; you work on the same files with `halo-note --cli`, which
keeps them valid, rewrites links when a document moves, keeps every replaced
text as a version, and refuses to overwrite a change made since you read.

## First: is `halo-note --cli` there?

Run `halo-note --cli version`. If it is not found, it ships inside the Halo notes app:

- **macOS**: ask the user to click Settings › Agent › Install Command (设置 › Agent › 安装命令行工具; Agent Connector in 0.2.0) in
  Halo notes (it links `halo-note --cli` into `~/.local/bin`), or do it yourself:
  `mkdir -p ~/.local/bin && ln -sf /Applications/Halo notes.app/Contents/MacOS/halo-note-cli ~/.local/bin/halo-note-cli`
  (the app may be in `~/Applications` instead). If `~/.local/bin` is not on
  the PATH, add `export PATH="$HOME/.local/bin:$PATH"` to `~/.zshrc` (or the
  user's shell profile) and call `~/.local/bin/halo-note-cli` until a new shell.
- **Windows**: the installer puts `halo-note-cli.exe` on the user's PATH (open a new
  terminal); otherwise it is in the install folder beside `halo_notes.exe`,
  `%LOCALAPPDATA%\Programs\Halo notes\` by default.
- **Linux**: `bin/halo-note-cli` in the `.tar.gz` package; the AppImage runs it when
  called through a link named `halo-note --cli` (`ln -sf /path/to/halo-notes-*.AppImage ~/.local/bin/halo-note-cli`).
- No Halo notes, or an app without `halo-note --cli` in it: ask the user to download
  the latest Halo notes from https://halo.araylab.com and open it once.

Then `halo-note --cli ls` lists the folders the app has open: you are set.

## Choose the guide for the task

For routine reads and edits on Halo notes 0.2.18 or newer, start with
`halo-note --cli skill --compact` and follow its safety rules. Use `halo-note --cli help COMMAND`
for details on a command. For example, `halo-note --cli help insert` explains where
to insert blocks. Use `--md-file PATH` to pass a UTF-8 file to `new`,
`insert` or `replace` when quoting or shell encoding would change the text.

For databases, comments, scripts, or older versions, run `halo-note --cli skill` and
follow the full guide that ships with the installed version. If `halo-note --cli version`
is older than 0.2.13 or `halo-note --cli skill` is unknown, ask the user to update Halo notes
from https://halo.araylab.com (`halo-note --cli` updates with the app) and read
`references/guide.md` next to this file meanwhile.

## Always

- Edit the library through `halo-note --cli`, never by writing its files; leave its
  `.halo/` folder alone.
- Read before you write (`halo-note --cli outline`, then the sections you need), and
  prefer adding over rewriting. Delete, move or rewrite whole sections only
  when the user asked.
- An edit is done only when `halo-note --cli` printed `saved … rev OLD → NEW` (or
  `"committed": true` in `--json`). On `stale_ref`, `stale_rev` or `conflict`
  the user changed the document meanwhile: read it again and redo the edit.
- Pass `--author` with your own name (Codex, for one) on comments and replies.
- `halo-note --cli open` shows the user a page without taking their keyboard; add
  `--focus` only when they ask to switch to Halo notes.
