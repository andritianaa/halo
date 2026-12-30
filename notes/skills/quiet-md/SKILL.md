---
name: quiet-md
description: Read, search, edit and organize the user's Quiet notes library (documents, Markdown notes, boards, databases — 数据库) with the `quiet` command line tool. Use it whenever a task touches the user's notes or knowledge base — "my notes", "my library", "Quiet", 笔记, 笔记库, 文档库, 知识库, 周报, 会议纪要, 待办, 数据库 — to find or summarize something in them, write a new note, update or reorganize existing ones, collect todos, query or fill a data table, draw a diagram on a board, or read, answer and resolve the comments the user left on a document (评论, 批注, "address my comments", "处理批注"). Edit the library through `quiet`, not by writing its files directly.
---

# Quiet: the user's notes library

Quiet keeps notes as plain files in the folders the user opened in it:
`.xml` documents, `.md` notes, `.excalidraw` boards and `.sqlite` 数据库. The
user edits them in the app; you work on the same files with `quiet`, which
keeps them valid, rewrites links when a document moves, keeps every replaced
text as a version, and refuses to overwrite a change made since you read.

## First: is `quiet` there?

Run `quiet version`. If it is not found, it ships inside the Quiet app:

- **macOS**: ask the user to click Settings › Agent › Install Command (设置 › Agent › 安装命令行工具; Agent Connector in 0.2.0) in
  Quiet (it links `quiet` into `~/.local/bin`), or do it yourself:
  `mkdir -p ~/.local/bin && ln -sf /Applications/Quiet.app/Contents/MacOS/quiet ~/.local/bin/quiet`
  (the app may be in `~/Applications` instead). If `~/.local/bin` is not on
  the PATH, add `export PATH="$HOME/.local/bin:$PATH"` to `~/.zshrc` (or the
  user's shell profile) and call `~/.local/bin/quiet` until a new shell.
- **Windows**: the installer puts `quiet.exe` on the user's PATH (open a new
  terminal); otherwise it is in the install folder beside `quiet_md.exe`,
  `%LOCALAPPDATA%\Programs\quiet.md\` by default.
- **Linux**: `bin/quiet` in the `.tar.gz` package; the AppImage runs it when
  called through a link named `quiet` (`ln -sf /path/to/quiet-md-*.AppImage ~/.local/bin/quiet`).
- No Quiet, or an app without `quiet` in it: ask the user to download
  the latest Quiet from https://quiet.md and open it once.

Then `quiet ls` lists the folders the app has open: you are set.

## Choose the guide for the task

For routine reads and edits on Quiet 0.2.18 or newer, start with
`quiet skill --compact` and follow its safety rules. Use `quiet help COMMAND`
for details on a command. For example, `quiet help insert` explains where
to insert blocks. Use `--md-file PATH` to pass a UTF-8 file to `new`,
`insert` or `replace` when quoting or shell encoding would change the text.

For databases, comments, scripts, or older versions, run `quiet skill` and
follow the full guide that ships with the installed version. If `quiet version`
is older than 0.2.13 or `quiet skill` is unknown, ask the user to update Quiet
from https://quiet.md (`quiet` updates with the app) and read
`references/guide.md` next to this file meanwhile.

## Always

- Edit the library through `quiet`, never by writing its files; leave its
  `.quiet/` folder alone.
- Read before you write (`quiet outline`, then the sections you need), and
  prefer adding over rewriting. Delete, move or rewrite whole sections only
  when the user asked.
- An edit is done only when `quiet` printed `saved … rev OLD → NEW` (or
  `"committed": true` in `--json`). On `stale_ref`, `stale_rev` or `conflict`
  the user changed the document meanwhile: read it again and redo the edit.
- Pass `--author` with your own name (Claude, Codex…) on comments and replies.
- `quiet open` shows the user a page without taking their keyboard; add
  `--focus` only when they ask to switch to Quiet.
