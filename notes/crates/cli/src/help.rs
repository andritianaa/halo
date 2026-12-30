//! `halo-note --cli help` and `halo-note --cli help COMMAND`: the overview, and each command
//! with its options and an example, so an agent need not read the whole
//! guide (`halo-note --cli guide`) to call one.

use crate::fail::{R, fail};

pub const HELP: &str = "halo-note --cli — read, search, edit and script a Halo notes library

  halo-note --cli ls [FOLDER] [-r] [--kind doc|md|board|table|folder] [--sort path|place|modified|created|title] [--paths]
  halo-note --cli find WORDS… [--title] [--exact] [--in FOLDER] [--limit N]
  halo-note --cli outline DOC                      headings with refs and sizes
  halo-note --cli read DOC[#REF] [--section] [--as md|text|xml|json] [--max-chars N]
  halo-note --cli blocks DOC[#REF] [--section|--no-heading] [--kind K] [--grep TEXT] [--done|--undone]
  halo-note --cli links DOC                        mentions out of and into DOC
  halo-note --cli path DOC|FOLDER [--relative]     where it is on disk (Halo notes's 复制路径)
  halo-note --cli check                            broken links, unreadable files, unused assets

  halo-note --cli new TITLE [--in FOLDER | --child-of DOC] [--md TEXT|- | --md-file PATH] [--kind doc|md|board|table] [--open]
  halo-note --cli new [TITLE] --template NAME [--in FOLDER]   从模板新建 ({{date}} {{title}}… filled)
  halo-note --cli templates [--in FOLDER]          the templates; `halo-note --cli template save ITEM` makes one
  halo-note --cli mkdir NAME [--in FOLDER]
  halo-note --cli insert DOC [--after|--before|--into|--end-of REF | --start | --end] --md TEXT|- | --md-file PATH
  halo-note --cli replace DOC#REF [--section] --md TEXT|- | --md-file PATH
  halo-note --cli delete DOC#REF [--section]
  halo-note --cli move DOC#REF --after|--before|--into REF [--section]
  halo-note --cli set DOC#REF [--text TEXT] [--done|--undone] [--kind K] [--seq-auto|--no-seq-auto] [--align A] [--bg C] [--color C] [--highlight C] [--wrap|--nowrap COLS]
  halo-note --cli replace-text DOC FIND WITH [--regex]   查找和替换 › 全部替换
  halo-note --cli tidy-spacing DOC                 整理本文空格
  halo-note --cli comments [DOC] [--in FOLDER] [--status open|solved|all]   评论: a page's, or every page's
  halo-note --cli comment DOC#REF TEXT [--quote PHRASE] | halo-note --cli comment DOC --page TEXT   a new one
  halo-note --cli comment reply|edit|react|solve|reopen|delete DOC ID …   answer, react, settle or remove one
  halo-note --cli rename ITEM TITLE | halo-note --cli rm ITEM…   ITEM: a document, or a folder (FOLDER/)
  halo-note --cli mv ITEM… FOLDER | halo-note --cli mv ITEM --before|--after ITEM | --start | --end [--in FOLDER]
  halo-note --cli duplicate ITEM [TITLE]           a copy beside it (\"TITLE 副本\")
  halo-note --cli pin|unpin ITEM…                  the sidebar's 置顶 list
  halo-note --cli lock|unlock ITEM…                锁定: no change to it (or in it) until unlocked
  halo-note --cli info ITEM                        文档信息: where, times, 字数, size
  halo-note --cli props DOC [--icon E] [--cover FILE] [--width W] [--reading on|off] [--refs on|off] …
  halo-note --cli convert DOC --to md|doc [--force]   转换为 Markdown / Halo notes 文档
  halo-note --cli export DOC --to FILE.md|FILE.svg [--all] [--force]   下载为

  halo-note --cli table DOC[#REF] [--view V] [--where 'F OP V']…   a 数据库's rows, filtered
  halo-note --cli table add|update|delete|import …  rows;  table field|view|new|rename|remove … its shape
  halo-note --cli board DOC[#REF]                  a 画板's elements; board add|rm|set|align|group|… 
  halo-note --cli history DOC [VERSION]            saved versions, or what changed since one
  halo-note --cli history save|label|delete|copy DOC …   版本历史's buttons
  halo-note --cli restore DOC VERSION              put a document back as it was
  halo-note --cli restore PATH --at TIME [--exact] a synced file or folder as it was then (removed files too)
  halo-note --cli log [PATH] [--by WHO] [--since T] a synced folder's changes: who (which agent), which device, what
  halo-note --cli show CHANGE [PATH]               one change, block by block
  halo-note --cli diff [PATH] [FROM [TO]]          what differs, block by block, from a change or time to another or to now
  halo-note --cli blame DOC                        who last changed each block, from which device, when
  halo-note --cli revert CHANGE | --batch ID       undo a change, or an agent's whole round, as a new change
  halo-note --cli trash [purge NAME…|empty] | halo-note --cli untrash NAME…   the trash
  halo-note --cli import PATH… [--in FOLDER]       files, a folder of notes, 思源笔记
  halo-note --cli settings [--trash-days N] [--history-limit N] [--pictures beside|top]   a top-level folder's settings
  halo-note --cli assets [clean [NAME…]]           pictures and files no document uses

  halo-note --cli folders [add PATH | remove NAME | rename NAME NEW | order NAME…]   the sidebar's top-level folders
  halo-note --cli open DOC[#REF] | --folder F | --trash   show it in Halo notes, at that block (keeps your keyboard; --focus to switch)
  halo-note --cli window front|fullscreen|center|size WxH|move X,Y|maximize|minimize|status   Halo notes's window
  halo-note --cli render DOC[#REF] --png [--width N] [--theme dark] [--section]   draw it into a PNG, as Halo notes shows it

  halo-note --cli run [FILE|-] [-e CODE]           a JavaScript script, as one transaction
  halo-note --cli call OP [JSON]                   any operation by name (what run's lib calls)
  halo-note --cli batch [JSON|-]                   several operations as one commit
  halo-note --cli mcp                              serve these as MCP tools on stdio
  halo-note --cli mcp --app [--web DIR]            the same, and Halo notes itself in an agent's side panel
  halo-note --cli guide [--compact]                the agent guide or its essentials
  halo-note --cli guide import [--in FOLDER] [--lang zh|en]   the 开始指南 as a new folder
  halo-note --cli help COMMAND                     one command in detail
  halo-note --cli telemetry [on|off|status]        the anonymous daily usage counts

Writes take --dry-run (show the diff, write nothing) and --expect-rev REV. A
write that would change nothing fails (no_match, no_change) and writes nothing.
Paths start with a top-level folder: the first part is one of the folders Halo notes
has open on this computer (`halo-note --cli ls` lists them), e.g. Halo notes Notes/工作/周报.
DOC is such a path (extension and a last / optional; a folder holding a document
of its own name is that document), a path or title only one document has, or an
id; `halo-note --cli ls --paths` prints them. REF is what outline/blocks print (#3~k7f2:
position and fingerprint), a position (#2.1) or a heading's text ('## 风险',
'#风险' or 风险; two headings of it: ambiguous_ref, listing their refs). New
things go to the --in folder, else the first folder. Global: --library DIR
(that folder on its own, paths starting in it), --json (or --format json): output
and errors as JSON. Exit codes: 0 done; 2 usage, bad_args; 3 not_found,
no_match, no_change, ambiguous, bad_ref, stale_ref; 4 stale_rev, conflict; 1 the
rest (io, confirm, exists, bad_kind…).

halo-note --cli is Halo notes itself (halo-note.exe, beside Halo: https://halo.araylab.com),
run as a command line.";

/// (names, usage and notes).
const COMMANDS: &[(&[&str], &str)] = &[
    (&["ls"], "halo-note --cli ls [FOLDER] [-r] [--kind doc|md|board|table|folder] [--sort path|place|modified|created|title] [--paths]

Lists a folder; with none, the top-level folders: those Halo notes has open, where each
is on disk and whether it opens (two of one name: use its key, which --json
shows, as the first part of a path). -r goes into subfolders. Each line:
path, [kind], last modified. --sort place: the sidebar's order (as dragged);
modified and created: newest first; the default is by path. --paths: only
each one's name as other commands take it (no extension, no date), one a line;
--json gives it as arg.

  halo-note --cli ls 工作 -r --kind doc
  halo-note --cli ls 工作 --kind doc --paths | while read -r d; do halo-note --cli outline \"$d\"; done"),
    (&["find", "search"], "halo-note --cli find WORDS… [--title] [--exact] [--in FOLDER] [--limit N]

Documents holding every word (any case) in their title or text, best first,
each with up to 2 matching blocks and their refs (5 in JSON). Default limit 20.
--title searches titles only and omits snippets. --exact matches a phrase,
or the entire title with --title. Both ignore case.

  halo-note --cli find 季度 预算 --in 工作"),
    (&["outline"], "halo-note --cli outline DOC

The document's rev, size and headings, each with its ref, level, seq_auto
(whether it numbers itself) and section size; a document without headings
lists its top-level blocks instead. Read this before reading or editing a
long document.

  halo-note --cli outline 周报"),
    (&["read", "cat"], "halo-note --cli read DOC[#REF] [--section|--no-heading] [--as md|text|xml|json] [--max-chars N]

The document (or the block REF; --section: the heading and its section;
--no-heading: the section without its heading) as
Markdown, plain text, DocxXML or JSON blocks. Prints at most 40000
characters unless --max-chars says otherwise (0: everything).

  halo-note --cli read 周报#'本周进展' --section"),
    (&["blocks"], "halo-note --cli blocks DOC[#REF] [--section|--no-heading] [--kind K] [--grep TEXT] [--done|--undone]

Blocks with ref, kind and text, filtered: --kind text|h1…h9|heading|bullet|
ordered|todo|code|quote|callout|table|image|board|datatable…, --grep (any
case), --done / --undone for todos. With #REF, only that block and its children.
--section includes a heading and its section. --no-heading omits the heading.
A heading also carries level and seq_auto (whether it numbers itself). Blocks
in a table's cells follow the table, with no ref of their own: the table's ref
and their row and column (from 1) instead.

  halo-note --cli blocks 发布计划 --kind todo --undone"),
    (&["links"], "halo-note --cli links DOC

@mentions of other documents in DOC (broken ones marked) and the documents
that mention DOC."),
    (&["path"], "halo-note --cli path DOC|FOLDER [--relative]

Where a document or folder is on disk: the file itself (.xml, .md, a 画板's
.excalidraw, a 数据库's .sqlite; a folder with a 正文: that document's file), or the
folder. --relative: its path from its top-level folder. What Halo notes's
复制路径 and 复制相对路径 copy, and every command takes either back as DOC.

  halo-note --cli path 周报
  halo-note --cli read '/Users/me/Documents/Halo notes/工作/周报.xml'"),
    (&["check"], "halo-note --cli check

The whole library: files that do not parse, mentions of documents that are
gone, empty documents, pictures and files no document uses."),
    (&["new"], "halo-note --cli new TITLE [--in FOLDER | --child-of DOC] [--md TEXT|- | --md-file PATH] [--kind doc|md|board|table] [--fields A,B,… | --csv TEXT|-] [--open]

--open shows it in Halo notes once written, as 新建 there does (`halo-note --cli open`).
--child-of: 新建子文档, a page under DOC (a Halo notes document), which becomes a
folder holding it, with DOC as the folder's 正文.

A new document (DocxXML; --kind md or --markdown for a .md file), its body
from Markdown; an empty board; or a 数据库 with the columns --fields names,
or from CSV text whose first row names them (types guessed from the values).

  halo-note --cli new 会议纪要 --in 会议 --md '# 议题\\n- [ ] 预算'
  halo-note --cli new 书单 --kind table --fields 书名,作者,状态
  halo-note --cli new 架构图 --kind board

halo-note --cli new [TITLE] --template NAME [--in FOLDER]: 从模板新建, a copy of template
NAME (`halo-note --cli templates`) with {{date}} {{time}} {{weekday}} {{title}}
({{date:YYYY/MM/DD}}, {{time:HH:mm}}; 日期 时间 星期 标题 too) filled in; a
folder template comes with everything in it. TITLE renames the copy.

  halo-note --cli new --template 周报 --in 工作"),
    (&["templates"], "halo-note --cli templates [--in FOLDER]

The templates of FOLDER's top-level folder (else of each): what is in its
模板 / Templates folder at the top, documents, Markdown, boards, 数据库 or whole
folders. `halo-note --cli new --template NAME` makes a page from one."),
    (&["template"], "halo-note --cli template save ITEM

存为模板: a copy of ITEM (a document or a folder) in its top-level folder's
模板 folder (made if missing; Templates in English), for 新建 › 从模板新建."),
    (&["mkdir"], "halo-note --cli mkdir NAME [--in FOLDER]"),
    (&["insert", "add"], "halo-note --cli insert DOC [--after|--before|--into|--end-of REF | --start | --end] --md TEXT|- | --md-file PATH

New blocks from Markdown; at the end by default. DOC#REF alone means
--after REF. --into puts them inside REF (a list item, quote, callout,
column) after its last child; --end-of at the end of heading REF's section.
A document that is one empty line is replaced. [[path or title]] mentions
another document: in its own top-level folder first, then in the others (several
there: ambiguous; write [[id]]).

  halo-note --cli insert 周报 --after '#3~k7f2' --md '- [ ] 补测试'
  halo-note --cli insert 周报 --after '## 本周进展' --md '- 发布了 0.2.8'
  halo-note --cli insert 方案 --end-of 风险 --md '- 许可证需要审核，见 [[法务/清单]]'"),
    (&["replace"], "halo-note --cli replace DOC#REF [--section] --md TEXT|- | --md-file PATH

The block (--section: the heading and its section) replaced by the Markdown."),
    (&["delete"], "halo-note --cli delete DOC#REF [--section]"),
    (&["move"], "halo-note --cli move DOC#REF --after|--before|--into|--end-of REF | --start | --end [--section]

  halo-note --cli move 方案#'风险' --section --after '#2~m4qa'"),
    (&["set"], "halo-note --cli set DOC#REF [--text TEXT] [--done|--undone] [--kind text|h1…h9|bullet|ordered|todo|quote|code]
      [--seq-auto|--no-seq-auto] [--align left|center|right] [--bg COLOR] [--color COLOR] [--highlight COLOR]
      [--wrap COLS] [--nowrap COLS]

Changes one block in place: its text (inline Markdown), a todo's state, its
kind, or that a heading numbers itself (--seq-auto, as typing \"1. \" on it
does in the app; --no-seq-auto turns it off; only headings take it); and as
the block menu's 对齐 and 颜色 do, its alignment, its fill (--bg: light-gray …
light-purple, medium-gray, gray, red, orange, yellow, green, blue, purple),
its text's color (--color: gray red orange yellow green blue purple) and
highlight (--highlight, the --bg colors). none clears one. A Markdown page
keeps no numbering, colors or alignment (bad_kind). On a table, --nowrap turns
自动换行 off for columns COLS (numbers from 1: 2,3; or all): their text keeps to
one line, cut with an ellipsis; --wrap turns it back on. Markdown pages keep it.
A block already so fails with no_change.

  halo-note --cli set 发布计划#'#7~p2ka' --done
  halo-note --cli set 周报#'本周进展' --seq-auto
  halo-note --cli set 周报#风险 --bg light-red --color red
  halo-note --cli set 周报#b12 --nowrap 2,3"),
    (&["replace-text", "substitute"], "halo-note --cli replace-text DOC FIND WITH [--regex]

查找和替换 › 全部替换: every hit of FIND in the title and text (any case, as the
find box), replaced, as one change; inline objects are left alone. --regex:
FIND is a regular expression and WITH may use $1, ${name}. Text matches as it
reads: bold, italic, links and inline code need no Markdown, and keep their
style. A FIND with Markdown marks (**粗**) that matches only as text is
replaced so, with a note on stderr. No hit: no_match (exit 3), with the
closest text and its refs, nothing written.

  halo-note --cli replace-text 周报 v1.2 v1.3
  halo-note --cli replace-text 周报 '(\\d+)月' '$1 月' --regex"),
    (&["comments"], "halo-note --cli comments [DOC] [--in FOLDER] [--status open|solved|all] [--all] [--solved]

评论: a page's threads, or (no DOC) those of every page in FOLDER and its
folders, the whole library without one; the open ones unless --status says
otherwise. Each has its id, status, what it is on (anchor: text, block, page,
or deleted when its words are gone — 原文已删除), the words (quote), the blocks
(refs) and every reply. --json for all of it.

  halo-note --cli comments 周报
  halo-note --cli comments --in 项目 --status all --json"),
    (&["comment"], "halo-note --cli comment DOC#REF TEXT [--quote PHRASE [--occurrence N]] [--author NAME]
halo-note --cli comment DOC --page TEXT
halo-note --cli comment reply DOC ID TEXT | edit DOC ID --reply RID TEXT
halo-note --cli comment react DOC ID EMOJI [--reply RID]
halo-note --cli comment solve|reopen DOC ID | delete DOC ID [--reply RID]

A new 评论 on a block: on PHRASE in its words (the Nth time it is there), on
all of them, or on the block itself when it has none (an image, a code block, a
画板); --page: on the whole page (全文评论). TEXT may use Markdown inline
(links, **bold**). The author is --author, else $HALO_NOTES_AUTHOR, else your
account's name: an agent writes its own name. `reply` answers a thread,
`edit` changes a reply, `react` gives an emoji on a reply (the first without
--reply; again takes it back), `solve` and `reopen` settle it or open it again,
`delete` removes a reply (the first: the whole thread) or the thread.

  halo-note --cli comment 周报#风险 '这里需要数据支持' --quote 进度落后
  halo-note --cli comment reply 周报 c3k9x2m1q8z0a '已补充' --author Codex
  halo-note --cli comment react 周报 c3k9x2m1q8z0a 👍
  halo-note --cli comment solve 周报 c3k9x2m1q8z0a"),
    (&["tidy-spacing", "spacing"], "halo-note --cli tidy-spacing DOC

整理本文空格: a space between Chinese and Latin letters or digits, everywhere
in the document (title, tables, folded text; not code), as the app's menu does."),
    (&["rename"], "halo-note --cli rename ITEM TITLE

A document or a folder (FOLDER/: a trailing slash says it is the folder). The
file follows the title. Mentions in other documents keep working. A top-level
folder is renamed with `halo-note --cli folders rename`."),
    (&["mv"], "halo-note --cli mv ITEM… FOLDER
halo-note --cli mv ITEM --before ITEM | --after ITEM | --start | --end [--in FOLDER]

Into FOLDER (a full path; a top-level folder's name alone: its top), as a
drag in the sidebar: documents and folders (FOLDER/), several at once in one
commit. Into another top-level folder the files go over and mentions of them
keep working. With a place, ITEM goes among its siblings in the sidebar's
order (`ls --sort place`): before or after one, first, last; --in moves it
there first.

  halo-note --cli mv 工作/周报 工作/旧 工作/草稿/ 归档
  halo-note --cli mv 工作/周报 --before 工作/月报"),
    (&["rm"], "halo-note --cli rm ITEM…

To the trash (a folder with what it holds), kept there as long as `halo-note-cli
settings` says (30 days unless changed); `halo-note --cli untrash` brings it back."),
    (&["table"], "halo-note --cli table DOC[#REF] [--table T] [--view V] [--where 'FIELD OP VALUE']… [--any]
      [--sort FIELD[:desc]]… [--group FIELD]… [--fields A,B] [--limit N] [--offset N]
      [--stats [sum,average…]] [--as json|csv|md]
halo-note --cli table add DOC[#REF] --set Field=Value … | --rows JSON|-
halo-note --cli table update DOC[#REF] ROW --set Field=Value … | --rows JSON|-
halo-note --cli table update DOC --where COND… --set Field=Value …
halo-note --cli table delete DOC[#REF] ROW… | --where COND…
halo-note --cli table duplicate DOC[#REF] ROW… | --where COND…     each copy right below its row
halo-note --cli table move DOC[#REF] ROW… --before ROW | --after ROW | --to N|start|end
halo-note --cli table import DOC (--csv FILE|- | --rows JSON|-) [--create-fields]
halo-note --cli table field add DOC NAME --type T [--options A,B] [--formula EXPR] [--link TABLE [--two-way] [--single]]
      [--lookup LINKFIELD.FIELD [--rollup R]] [--format F] [--after FIELD]
halo-note --cli table field change DOC NAME [--name NEW] [--type T] [--options A,B] [--add-option X] [--remove-option X]
      [--rename-option OLD=NEW] [--formula EXPR] [--link TABLE] [--lookup L.F] [--format F]
halo-note --cli table field rename DOC NAME NEW  |  halo-note --cli table field delete DOC NAME…
halo-note --cli table field duplicate DOC NAME   复制字段: \"NAME 副本\" after it, its cells copied
halo-note --cli table view DOC                   the views and their settings
halo-note --cli table view add DOC NAME [--kind grid|kanban|calendar|gantt|form]
halo-note --cli table view set DOC NAME [--where COND]… [--any] [--sort F[:desc]]… [--group F]… [--hide A,B]
      [--show A,B] [--nowrap A,B] [--wrap A,B] [--order A,B…] [--stack F] [--date F] [--end F] [--stats F=sum,…] [--clear filter|sort|group|stats|hidden]
halo-note --cli table view rename DOC NAME NEW  |  halo-note --cli table view delete DOC NAME
halo-note --cli table new DOC NAME [--fields A,B | --csv FILE|-]   another table in the file
halo-note --cli table rename DOC NAME NEW  |  halo-note --cli table remove DOC NAME [--force]

A 数据库 file, or the 数据库 block REF in a document; --table picks one of
its tables (the first by default). Rows have ids that last (r12).

Reading: every row in the table's order, or with --view a view's 筛选, 排序,
分组 and hidden fields; --where / --sort / --group add to the view (their
sorts and groups come first). OP: = != ~ (contains) !~ > >= < <= empty
notempty before after, or 等于 不等于 包含 不包含 为空 不为空 早于 晚于; only those
the field's type takes (the error lists them). Conditions hold together;
--any: any of the given ones. A date compares with a day (2026-11-26) or one
relative to today: today, yesterday, tomorrow, this_week, last_week,
next_week, this_month, last_month, next_month, past_7, next_7, past_30,
next_30, or any number: past_14 (今天, 本周, 过去 7 天内 …). Grouped output comes in sections (JSON:
groups with field, value, count, rows). --stats gives each column's 统计
(numbers sum/average/min/max, dates earliest/latest, checkboxes
checked/unchecked, the rest filled/unique, or the view's own), or the ones
named. --as csv|md prints the shown rows and fields as CSV or a Markdown
table. The output lists the file's tables and views, and each field's type,
options, formula, link or lookup.

Writing: values are text as the app shows them, written as if pasted:
numbers, dates, checkboxes (true/false), select options (new ones are
added), several joined with commas; a link (关联) takes the other table's
rows by their first field's text, or by id (r12). Computed fields
(formula, lookup, auto_number, created/modified time) cannot be written.
--rows takes [{\"Field\": value}]; for update each needs \"_id\". import
adds rows by column name: a column no field has is an error unless
--create-fields (its type guessed from the values).

Fields: types by key or the app's name (single_select or 单选, link or 关联…):
text single_select multi_select person date attachment number checkbox url
formula lookup auto_number phone email location barcode progress currency
rating link created_time modified_time. A formula is checked before it is
saved (bad_formula, with where). A type change converts the cells and says
how many could not be. --format: plain, thousands, percent, a digit
(decimals), currency=$, stars=N, prefix=X, time, a date format (dash, cn…).
The first field cannot be deleted; the last view and the last table cannot
be removed; a table other tables link to needs --force (those links turn to
text). A view's --nowrap fields keep their text to one line, cut with an
ellipsis, in any row height (自动换行 off; --wrap turns it back on). The subcommand words come first: a document called view, new, field…
is named by its file name (view.sqlite) or path.

  halo-note --cli table 书单 --view 在读 --where '评分 >= 9' --sort 评分:desc
  halo-note --cli table 书单 --where '读完 = this_month' --stats --as md
  halo-note --cli table update 书单 --where '状态 = 想读' --set 状态=在读
  halo-note --cli table field add 书单 作家 --type link --link 作者 --two-way
  halo-note --cli table view set 书单 看板 --group 状态 --hide 备注
  halo-note --cli table view set 书单 表格 --nowrap 简介"),
    (&["board"], "halo-note --cli board DOC[#REF] [--full]
halo-note --cli board add DOC[#REF] --elements JSON|- [--replace]
halo-note --cli board rm DOC[#REF] ID…
halo-note --cli board set DOC ID… [--x N] [--y N] [--stroke #hex] [--fill #hex|none] [--opacity 0-100] [--link URL|none]
halo-note --cli board duplicate|front|back|forward|backward|group|ungroup|lock|unlock DOC ID…
halo-note --cli board align DOC left|right|top|bottom|center|middle ID…
halo-note --cli board distribute DOC x|y ID…  |  halo-note --cli board flip DOC x|y ID…

A 画板 file, or the board block REF in a document. `board` lists elements
(id, type, position, size, text or label, arrow ends) and their bounds;
--full adds the scene as Excalidraw JSON. `board add` takes Excalidraw
element skeletons, as convertToExcalidrawElements does: type (rectangle,
ellipse, diamond, text, arrow, line, frame), x, y, optional width, height,
label: {text}, text (for text), strokeColor, backgroundColor, id (to point
arrows at), start/end: {id} for arrows. New elements go on top; --replace
clears the board first. The rest are the selection's menu: set moves
elements (their labels with them) and colors them; duplicate (the copy
offset, as ⌘D), the layer order, 组合 (an element in a group brings its
group, as a click does), 对齐 (2 or more), 分布 (3 or more), 翻转, 锁定.

  halo-note --cli board add 架构图 --elements '[{\"type\":\"rectangle\",\"id\":\"a\",\"x\":0,\"y\":0,\"label\":{\"text\":\"App\"}},{\"type\":\"rectangle\",\"id\":\"b\",\"x\":300,\"y\":0,\"label\":{\"text\":\"CLI\"}},{\"type\":\"arrow\",\"x\":100,\"y\":35,\"start\":{\"id\":\"a\"},\"end\":{\"id\":\"b\"}}]'"),
    (&["history"], "halo-note --cli history DOC [VERSION]
halo-note --cli history save DOC [--label NAME]
halo-note --cli history label DOC VERSION [NAME]
halo-note --cli history delete DOC VERSION…
halo-note --cli history copy DOC VERSION [TITLE]

The versions kept of DOC, newest first (each save keeps the text it
replaced). With VERSION (its name, or 1 for the newest, 2 …): what changed
from it to now. The rest are 版本历史's buttons: save (保存当前版本, named
or not), label (重命名; no NAME clears it), delete, copy (另存为副本: a new
document from that version, \"<title>（<name or time>）\" by default)."),
    (&["restore"], "halo-note --cli restore DOC VERSION
halo-note --cli restore PATH --at TIME [--exact] [--all] [--dry-run]

DOC put back as it was at VERSION. What it has now is kept as a version
first, so a restore can itself be undone.
--at: a file or folder of a synced folder (FOLDER/path, or a path on disk;
FOLDER alone for all of it) as the cloud's history had it at TIME (see
`halo-note --cli help log`), files removed since put back too; files made since stay
unless --exact. The restoring goes up as a new change, so it can be undone
the same way. Halo notes's own files (.halo/) stay as they are unless --all.

  halo-note --cli restore Notes/周报 --at yesterday
  halo-note --cli restore Notes --at \"2026-12-08 15:00\" --dry-run"),
    (&["log"], "halo-note --cli log [PATH] [--in FOLDER] [--by WHO] [--since TIME] [--limit N] [--all] [--json]

A synced folder's changes, newest first, from the cloud's history: each with
its id, time, who made it (the agent, from the CLI or MCP; your own edits
just name the device) and from which device, and the files it touched. PATH
(FOLDER/path, a path on disk, or FOLDER) keeps the changes that touched it,
a file removed since included; without it, --in FOLDER or the only synced
folder. --by keeps those whose writer or device has WHO in it. Halo notes's own
files (.halo/) are left out unless --all.
TIME: 2h, 3d, 1w (ago), yesterday, 15:00 (today), 2026-12-08 15:00.
A CHANGE (show, diff, restore --at): an id or its start, @0 the newest, @1
the one before …, or a TIME (the last change by then).

  halo-note --cli log Notes/周报 --by codex
  halo-note --cli show @0"),
    (&["show"], "halo-note --cli show CHANGE [PATH] [--in FOLDER] [--all] [--json]

What one change (see `halo-note --cli help log`) did: for each file, a page's blocks
added (+), removed (-) and changed (~, before → after); other text by line;
anything else by size. PATH keeps one file or folder."),
    (&["blame"], "halo-note --cli blame DOC [--limit N] [--json]

Each block of a synced page (DocxXML or Markdown) with the change it last
changed in: its id, when, who (the agent, or the device for your own edits).
Blocks changed on disk and not synced yet say so. It looks back over the
newest N versions (60); a block the same in all of them names the oldest.

  halo-note --cli blame Notes/周报"),
    (&["revert"], "halo-note --cli revert CHANGE [PATH] [--take PATH]… [--dry-run] [--json]
halo-note --cli revert --batch ID [PATH] [--take PATH]… [--dry-run]

Undo a change (see `halo-note --cli help log`), or with --batch every change one
round of an agent made (a CLI, MCP or script process is one round, or what
HALO_NOTES_BATCH named; `halo-note --cli log --json` shows each change's batches), as a new
change, which can itself be undone. PATH keeps one file or folder. A file
changed since is merged block by block where it is a DocxXML page (the
round's blocks undone, later edits kept); where that can't be done it is
left as it is and listed, unless --take names it (then the later changes to
it are undone too; they stay in the history).

  halo-note --cli revert --batch 3f9a1c2b7d0e --dry-run
  halo-note --cli revert @0"),
    (&["diff"], "halo-note --cli diff [PATH] [FROM [TO]] [--in FOLDER] [--all] [--json]

What differs in a synced folder or one of its files, from FROM (a change or
time, see `halo-note --cli help log`; the last change without it) to TO (another; the
files as they are now without it), as `halo-note --cli show` shows it.

  halo-note --cli diff Notes/周报 yesterday
  halo-note --cli diff Notes @3 @0"),
    (&["trash"], "halo-note --cli trash [--in FOLDER]
halo-note --cli trash purge NAME… --force  |  halo-note --cli trash empty --force

What is in the trash (kept 30 days unless `halo-note --cli settings` says otherwise),
with ids for `halo-note --cli untrash`. Each top-level folder has its own; untrash puts
a document back where it was. purge (彻底删除) and empty (清空回收站) delete
for good: they need --force (else error confirm), or --dry-run to see what
would go."),
    (&["untrash"], "halo-note --cli untrash NAME…

Brings the documents and folders called NAME (or with that id) back from the trash, to where they were."),
    (&["import"], "halo-note --cli import PATH… [--in FOLDER]

Copies into the library, the originals left alone: a file — Markdown (.md,
.txt; pictures beside it are copied in), DocxXML (.xml), CSV/TSV (as a
数据库), .excalidraw (as a 画板); a folder of notes (Obsidian, Typora, any
Markdown) as a folder, its sub-folders, front matter and file times kept,
![[embeds]] found as Obsidian finds them, hidden folders and node_modules
skipped; or 思源笔记 (a workspace, its data folder, a notebook, a .sy.zip),
several notebooks inside one folder, each database a 数据表 (related ones in
one file), with a report of what changed form (siyuan in the JSON: degraded,
block_refs, broken_refs, tables, table_losses, databases …)."),
    (&["settings"], "halo-note --cli settings [--in FOLDER] [--trash-days N] [--history-limit N] [--pictures beside|top] [--set KEY=VALUE]…

设置 › 文档库 for each top-level folder (or the one --in names): how many days
the trash keeps things (1–30), how many versions each document keeps (1–30),
and where new pictures go (图片存放位置): beside, in each document's own
<name>.assets folder (the default), or top, in the folder's .assets.
Also shows where 快速笔记 go (the app's preference; set it in the app), and
设置 › 编辑, which --set changes (the app takes it when it next comes forward):
  backspace_to_title, cjk_spacing, markdown_shortcuts, auto_pair,
  smart_punctuation, calculate, vim, vim_switch_input, code_wrap,
  typewriter, smooth_caret, paragraph_focus, page_numbers, spell_check,
  grammar_check   on | off
  insert_menu list | tiles          quick_new last | document | markdown
  code_indent 4 | 2 | tab           paste formatting | text
  image_width original | 25 | 50 | 75 | 100
  image_align center | left         comments_pane always | when_needed
and 设置 › 网络与隐私 › 发送崩溃报告 (Send crash reports): crash_reports on | off
e.g. halo-note --cli settings --set code_wrap=on --set code_indent=2"),
    (&["assets"], "halo-note --cli assets | halo-note --cli assets clean [NAME…]

清理未使用的图片和附件: the files in .assets and in the documents' own
<name>.assets folders that no document uses, with sizes;
clean moves them (or the ones named) out, as the app does."),
    (&["info"], "halo-note --cli info ITEM

文档信息: path, id, kind, top-level folder, created and modified, pinned, the
file on disk; created as the row under the app's title says it (a date in the
front matter, created or date, first); for a document 字数 and 字符数 (as the app counts), bytes, versions
kept and rev; for a folder how many documents and folders it holds."),
    (&["props"], "halo-note --cli props DOC [--icon EMOJI|none] [--cover FILE|none] [--cover-x N] [--cover-y N]
      [--width standard|wide|full] [--reading on|off] [--refs on|off] [--outline on|off]
      [--info-row off|created,modified]
      [--set KEY=VALUE]… [--type KEY=text|list|number|checkbox|date|datetime]…
      [--add KEY=ITEM]… [--remove KEY=ITEM]… [--rename OLD=NEW]… [--unset KEY]…
      [--yaml TEXT]

A document's own settings, shown, or set: 文档图标, 封面 (a picture copied
in; -1…1 places it), 页宽, 阅读模式, 显示引用列表, the pinned 目录, the
文档信息 row under the title. Icon and cover are a Halo notes document's.

属性 (a Markdown file's front matter, a Halo notes document's <properties>), as
the panel under the title edits them: --set gives a value (in the type the
property has; a new one's from what it looks like: 5, 2026-12-05, true…;
tags and aliases take items split at commas); --type changes a type,
keeping what fits; --add and --remove change a list's items; --rename and
--unset; --yaml replaces them all with that YAML. Each flag repeats; only
the lines of what changed are rewritten in the file.

  halo-note --cli props 周报 --icon 📝 --width wide
  halo-note --cli props 三体 --set 状态=在读 --add tags=科幻,小说 --type 评分=number"),
    (&["convert"], "halo-note --cli convert DOC --to md|doc [--force]

转换为 Markdown / 转换为 Halo notes 文档: the file changes format (its text before is
kept as a version). What the other format cannot hold (colors, columns,
icon and cover…; front matter the other way) is listed in error confirm;
--force goes ahead."),
    (&["export"], "halo-note --cli export DOC --to FILE.md [--all] [--force]
halo-note --cli export BOARD --to FILE.svg|FILE.excalidraw
halo-note --cli export --git DEST [--in FOLDER]

下载为 → Markdown: 仅文本, or with --all 所有内容 (pictures, files and each
画板's SVG and .excalidraw in assets/ beside it). A 画板 exports as SVG or
Excalidraw. An existing file needs --force. PDF and printing need the app; a
数据库 exports with `halo-note --cli table DOC --as csv`.

--git: the folder and its whole history as a Git repository in DEST (new or
empty; several folders: one each in DEST/<name>), one commit per version, by
who wrote it, from which device, at its time: the cloud's history, so the
folder must sync (`halo-note --cli sync on`). Versions whose
contents are gone (older history thinned) are left out. Run again on the same
DEST: what is new is added, and files you changed there are left as they are."),
    (&["batch"], "halo-note --cli batch [JSON|-]

A JSON list of operations, [{\"op\": NAME, \"args\": {…}}, …] (the names
`halo-note --cli call` takes), from the argument or stdin, run in order as one
commit: if one fails, nothing is written. The output has each one's result
under results, and what was written under changes.

  echo '[{\"op\":\"mkdir\",\"args\":{\"name\":\"归档\"}},{\"op\":\"mv\",\"args\":{\"doc\":\"周报\",\"folder\":\"归档\"}}]' | halo-note --cli batch"),
    (&["run"], "halo-note --cli run [FILE|-] [-e CODE] [--timeout SECS] [--dry-run]

A JavaScript script against `lib` (see `halo-note --cli guide`, \"Script API\"). The
whole script is one transaction: if it throws or times out (60 s), nothing
is written. Top-level await and return work; a returned value is printed.

  halo-note --cli run -e 'return lib.find(\"预算\").results.map(r => r.path)'"),
    (&["call"], "halo-note --cli call OP [JSON|-]

Any operation by its name with JSON arguments, as `lib.call` in a script.
Operations: ls find load outline read blocks links check history trash_list
info props settings assets (reading; props and settings also write);
insert replace remove move set create mkdir rename mv trash pin unpin lock unlock
duplicate restore untrash import convert replace_text tidy_spacing
comments comment_add comment_reply comment_edit comment_react comment_solve
comment_reopen comment_delete
trash_purge version_save version_label version_delete version_copy
assets_clean table table_add table_update table_delete table_duplicate
table_move table_import table_field_add table_field_change
table_field_duplicate table_field_delete table_views table_view_add
table_view_set table_view_rename table_view_delete table_new table_rename
table_remove board board_add board_remove board_set board_act; export
(shell only). Arguments are the commands' options by name, the
document as \"doc\" and a block as \"at\". `load` is what lib.doc does:
a document's path, title and rev loaded into the script (not shown in the
app; that is `halo-note --cli open`).

  halo-note --cli call blocks '{\"doc\": \"周报\", \"kind\": \"todo\", \"done\": false}'"),
    (&["mcp"], "halo-note --cli mcp [--library DIR]

An MCP server on stdin/stdout with two tools: `halo-note --cli` (a command line) and
`halo_notes_run` (a script). For agents that speak MCP but have no shell. E.g. in
an MCP client's settings: {\"command\": \"halo-note-cli\", \"args\": [\"mcp\"]}

  halo-note --cli mcp --app [--web DIR] [--library DIR]

Also Halo notes itself in the agent's side panel (Codex's MCP Apps): the tools
`open_halo`, `open_in_halo` and `search_notes` (the composer's @-mentions),
the page `ui://halo/panel` and each document as `halo://doc/PATH`. The page
edits the real files through a server on 127.0.0.1 (a random port, a token of
its own), which takes the same write lock as the app. DIR: the web build
(else HALO_NOTES_WEB_DIR, else ../Resources/web beside this program, else the copy
fetched once per version from halo.araylab.com, ~11 MB).

  halo-note --cli mcp --fetch-web

Fetches that copy now, if it isn't here yet, and prints its folder."),
    (&["folders"], "halo-note --cli folders [ls] | halo-note --cli folders add PATH [--force] | halo-note --cli folders remove NAME|PATH|KEY
halo-note --cli folders rename NAME|PATH|KEY NEW | halo-note --cli folders order NAME|KEY…

The top-level folders Halo notes's sidebar lists on this computer (主页), as
添加文件夹 / 从侧栏移除 in the app keep them: each line is name, path on disk,
key, and `default` for the one new things go to. `add` opens a folder where it
is (nothing is copied; a hidden .halo folder is made in it); it must exist,
not be open already, not be inside one that is open, not hold one, and not be
a disk's top, the home folder or a system folder. A folder with a great many
files (dependencies and build output not counted) asks first, as the app does:
--force adds it anyway.
`remove` takes it off the sidebar; its files stay as they are. `rename`
renames the folder on disk (重命名); `order` puts the ones named first, in
that order, as a drag in the sidebar. A running
Halo notes shows the change within a few seconds. --dry-run checks, writes nothing.

  halo-note --cli folders add ~/Documents/Notes
  halo-note --cli folders remove Notes"),
    (&["window", "windows"], "halo-note --cli window front | fullscreen [--exit] | center [--screen N] | size WxH
halo-note --cli window move X,Y [--screen N] | maximize | minimize | status [--json]

Halo notes's window, as the user would arrange it. `front` brings Halo notes forward
without changing what it shows, starting it when it isn't running; every other
command needs it running (not_running, exit 1). The rest act on the front
window, or the one --window names: its number in `status` (1 is the front
one), its id, or words of its title.
`size` and `move` are in points (what the system's display settings call the
screen's size), `move` from the top-left of the window's screen, or of screen
N (1 the main one; `status` lists them). `center` uses the screen's free part,
without the menu bar and Dock. `fullscreen --exit` leaves full screen; size,
move and center ask for that first (bad_state). Each prints the window as it
is afterwards, as `status` does: number (* in front), size, place, screen,
fullscreen or maximized, title. On Wayland an app may not place its windows:
move and center fail with unsupported. --dry-run prints the request only.
This talks to the running app over a channel of its own that only your user
can open; a web page's `halonotes://` link can't move windows.

  halo-note --cli window front
  halo-note --cli window size 1280x800 && halo-note --cli window center
  halo-note --cli window move 0,0 --screen 2
  halo-note --cli window status --json"),
    (&["render"], "halo-note --cli render DOC[#REF] --png [--out FILE.png] [--width N] [--scale N] [--theme light|dark] [--section]
halo-note --cli render BOARD --png [--region X,Y,W,H | --elements ID,… | --frame NAME]

Draws a document as Halo notes shows it into a PNG, to look at what was written:
tables, equations, Mermaid diagrams, code, pictures, embedded tables and
boards, in the light or dark look. The app draws it out of sight: no window
shows, the user's work is not interrupted, nothing in the library changes,
and Halo notes needn't be running. It takes a few seconds.
A block (DOC#REF) is cut out of the page with a little margin; with
--section a heading takes its whole section. --width is the page's width in
points (900; a wide table may need more), --scale the pixels per point (2).
A 画板 is its own picture, as its image export: all of it, or a rectangle of
the board (--region, in its coordinates as `halo-note --cli board` lists them), some
elements (--elements, labels go with their shapes) or a frame (--frame, its
name or id). Without --out the picture goes to the temporary folder's
halo-render/, named after the document; the path is printed (--json: file,
width, height). Needs macOS or Windows (unsupported elsewhere).

  halo-note --cli render 周报 --png
  halo-note --cli render '周报#本周进展' --section --png --theme dark
  halo-note --cli render 架构图 --png --frame 登录流程 --out /tmp/login.png"),
    (&["sync"], "halo-note --cli sync login [--device | --email [ADDRESS] [--code CODE]] | logout [--everywhere] | status [--json] | check [--json]
halo-note --cli sync devices [--json] | devices sign-out ID
halo-note --cli sync on FOLDER [--join LIBRARY [--merge]] | off FOLDER | now [FOLDER] [--merge]
halo-note --cli sync conflicts [FOLDER] [--json] | resolve DOC --keep mine|theirs|both
halo-note --cli sync list-remote | clone LIBRARY DEST | history DOC | restore DOC VERSION | export DEST
halo-note --cli sync deploy [--wrangler | --token-stdin] [--name N] [--domain HOST] [--storage auto|do|r2] [--region R] [--quota-gb N]
halo-note --cli sync connect LINK | connect ADDR KEY | connect - | recover ADDR [--wrangler | --token-stdin] | server [official|ADDR] | pair | rotate-key | upgrade-server [--name N] [--wrangler | --token-stdin]
halo-note --cli sync space [LIBRARY [--history | --duplicates] [--type T] [--sort S] [--limit N] [--offset N]] [--json]
halo-note --cli sync space clear LIBRARY [--older-than 30d | --deleted | --internal | --path P…] | remove LIBRARY | purge LIBRARY
halo-note --cli sync mirror [URL --in FOLDER [--branch B] [--token -] | --in FOLDER [--repo OWNER/NAME | --create NAME] [--branch B]] [--now] [--off] [--force]
halo-note --cli sync enter-code [--code CODE]

Halo notes's cloud sync. This computer's CLI and app are one device: one sign-in
(kept in the system keychain), one set of synced folders. `login` opens the
browser to sign in with Google (--device: a code to enter on another device;
--email: a code sent to the address, typed here, or, without a terminal, sent
now and given with --code afterwards);
`logout --everywhere` signs every device of the account out first. `devices`
lists where the account is signed in; `devices sign-out ID` signs one out
(its folders stay on it).
`on` uploads a top-level folder (resumable) and keeps it synced; --join links
it to a library already in the cloud instead of making one; with --merge the
two are put together at once (a file both have, differently, keeps this one
and gets the cloud's as a conflict copy), a copy of the folder kept first,
and a folder syncing with another library moves over to this one. `off` stops; the
files stay. `now` syncs one folder, or every synced one (one that can't says
why on its line, the rest still sync); when both the folder and the
cloud already had files, --merge puts them together. `conflicts` lists the
documents both this device and another changed in the same place, still to
decide (Halo notes kept this device's; the app shows a bar on each); `resolve`
decides one: --keep mine leaves it, theirs takes the other device's, both
keeps the two. A file deleted or moved away since: theirs brings their
version back, mine lets it go. `list-remote` lists the
cloud's libraries, `clone` downloads one into a new or empty DEST and adds it
to Halo notes's folders. `history` lists a document's cloud versions (DOC as
FOLDER/path or a path on disk), `restore` puts one back (its number or
commit) as a new edit. `export` downloads every library into DEST.
`space` shows the account's cloud space, each library's share by type, its
version history and what clearing would free; `space LIBRARY` lists its
largest files (--history: what older versions hold, --duplicates: files with
the same contents, stored once; --type pictures|attachments|documents|tables,
--sort size|name|time|versions). `space clear` clears a library's version
history: all of it, or only older than a time, deleted files', Halo notes's own
(--internal) or some files' (--path, repeatable). `space remove` deletes a
library no folder here syncs with from the cloud (30 days to bring it back);
`space purge` deletes a removed one for good.
`mirror URL --in FOLDER` copies the folder's whole history, one Git commit per
version, to a Git repository (GitHub, Gitea, any https address) and keeps it
there: `sync now` pushes what is new, at most every 10 seconds. One way only:
nothing comes back from it. The folder must sync (its cloud history is what
goes). The token (one that can write
the repository) comes from HALO_NOTES_MIRROR_TOKEN or stdin with --token - and is
kept in the system keychain; files over 100 MB stay out on GitHub. With the
GitHub CLI installed and signed in, `--repo OWNER/NAME` (a bare NAME is under
your own account) or `--create NAME` (a new private repository) replaces both
the URL and the token: gh's own sign-in is used, so nothing is copied. Without
URL it lists the mirrors; --now pushes them now; --off stops (the repository
stays); --force overwrites a branch something else pushed to, or starts over
when the folder's history changed (a folder synced with another library).
`enter-code` opens a folder an older Halo notes encrypted that this device can't,
with the recovery code exported then (any case, dashes and spaces as you like;
an older code's 24 words work too), and syncs it now as an ordinary folder.
Nothing of the code is kept; devices still on an older version update to sync
it again. Updating Halo notes on the other devices does the same without a code.
`check` says which proxy sync goes through and whether the server this
computer syncs with (Halo notes's, or your own) and Google's sign-in can be
reached, with a hint when the server can't be. The proxy is HTTPS_PROXY or ALL_PROXY when
set, else the system's (Windows's and macOS's proxy settings, an automatic
PAC setup too); each proxy is tried in turn, then a direct connection.
HALO_NOTES_CLOUD_API picks the service (default https://api.halo.invalid).

A server of your own: `deploy` puts Halo notes's sync server on your Cloudflare
account (the free plan is enough; no Halo notes account, no Google sign-in) and
connects this computer to it. It needs a Cloudflare API token, piped in with
--token-stdin or in CLOUDFLARE_API_TOKEN; with neither it prints the page that
makes one with the right permissions. --wrangler takes wrangler's sign-in instead
(`npx wrangler login`, one Allow in the browser; needs Node.js). --domain HOST also serves it on a
hostname of a domain in the account (workers.dev isn't reachable from
mainland China); --region picks where the data lives (enam, wnam, sam, weur,
eeur, apac, oc, afr, me; default: near this computer). It prints a link that
connects any device: `connect LINK` on another computer (`connect -` reads it
from stdin), or `pair` for a one-time code and a QR code to scan with a phone.
`rotate-key` makes a new key (the old link stops working; connected devices
stay). `recover ADDR` makes one with the Cloudflare account the server runs on,
when no device is connected any more and the link is lost (the token kept from
deploying here, else --token-stdin / --wrangler), and connects this computer. `upgrade-server` brings the server to this version. `server` says which
server this computer syncs with; `server official` goes back to Halo notes's, and
`server ADDR` to an own one connected before. Each keeps its own sign-in and
folders. `devices` lists and signs out devices of your server too.

  halo-note --cli sync deploy --token-stdin < token.txt
  npx wrangler login && halo-note --cli sync deploy --wrangler
  halo-note --cli sync on Notes
  HALO_NOTES_MIRROR_TOKEN=github_pat_… halo-note --cli sync mirror https://github.com/me/notes --in Notes
  halo-note --cli sync mirror --in Notes --repo me/notes
  halo-note --cli sync mirror --in Notes --create halo-notes
  halo-note --cli sync history Notes/周报.xml && halo-note --cli sync restore Notes/周报.xml 2"),
    (&["feishu", "lark"], "halo-note --cli feishu login [--lark] [--app ID [--secret-stdin] [--device-code]] | logout | whoami | status [--json]
halo-note --cli feishu spaces | tree PLACE [--depth N | -r]
halo-note --cli feishu link FOLDER PLACE [FOLDER PLACE …] [--dry-run] [--no-sync] [--delete-on-feishu] | link --batch JSON|-
halo-note --cli feishu unlink FOLDER|DOC… [--dry-run] | sync [FOLDER|DOC…|--all] [--watch [--interval S]]
halo-note --cli feishu pull DOC-URL [FOLDER] | open DOC… [--browser]

Two-way sync with Feishu (飞书) and Lark docs and wiki, as 设置 › 同步 › 飞书 in
the app: the CLI and the app on this computer share one Feishu account (its
secrets in the system keychain), the same connections (kept in the folder's
metadata, so they reach your other devices) and a lock per folder.

`login` connects an account: by default Feishu makes a personal app for you
(scan the first code with the Feishu app, or open its link), then asks you to
allow Halo notes into your docs (a second code); --lark for Lark (international).
--app ID uses an app you or your admin made (its App Secret piped in with
--secret-stdin, or typed), signing in through the browser (the app must list
http://127.0.0.1:47823/callback as a redirect URL) or, --device-code, a code.
With --json the codes come as JSON lines on stderr ({\"event\":\"confirm\",…}).
`logout` forgets the sign-in here; `whoami` says who Feishu says you are.

PLACE is a wiki space, a wiki node or a drive folder: its link (…/wiki/space/7…,
…/wiki/TOKEN, …/drive/folder/TOKEN), or space:ID, node:TOKEN, folder:TOKEN,
my-space. `spaces` lists the wiki spaces you can see; `tree` what is in a place.

`link` pairs a top-level folder (one in `halo-note --cli folders`) with a place on
Feishu and syncs it once: documents both ways, sub-pages as child documents,
folders as pages, renames, moves;
something removed on one side goes to the other's trash (Halo notes's, or the
「从 Halo notes 删除」 page on Feishu; --delete-on-feishu deletes there instead).
Sheets, mind maps and the like come as read-only links. --dry-run says what
would happen: how many documents go down and up, and which documents hold
what Feishu can't (the files here keep it all). Several pairs at once, or
--batch with [{\"folder\": …, \"to\": …}]; --json gives each one's result.
`sync` syncs every connection (or those named; a document syncs the
folder it is in), each on its line; --watch keeps going every --interval
seconds (60), and signed in with an app of your own, sooner: Feishu's event
feed wakes it when a synced document changes. Edits both sides made to one block are a conflict: this side's
text stays, Feishu's is kept for you to pick in Halo notes. `pull` makes a document
from a Feishu document's link and keeps it synced (in a folder that isn't
linked as a whole); `open` prints a synced document's Feishu address.
`unlink` stops; both sides keep what they have.
HALO_NOTES_FEISHU_TOKEN gives a user access token instead of signing in (scripts
against a test tenant; HALO_NOTES_FEISHU_BRAND=lark for Lark; HALO_NOTES_FEISHU_APP_ID
and HALO_NOTES_FEISHU_APP_SECRET give --watch its event feed); HALO_NOTES_FEISHU_TOKEN_CMD
names a command that prints one, run again when Feishu turns it down;
HALO_NOTES_FEISHU_TRACE prints each request to Feishu on stderr. A sync tells its
progress on stderr (JSON Lines with --json, event progress; none
with --quiet); stdout keeps the result.

  halo-note --cli feishu login
  halo-note --cli feishu link Notes https://example.feishu.cn/wiki/space/7123456789 --dry-run
  halo-note --cli feishu pull https://example.feishu.cn/docx/AbCd… Inbox && halo-note --cli feishu sync --watch"),
    (&["open"], "halo-note --cli open DOC[#REF] [--focus] [--dry-run] | halo-note --cli open --folder FOLDER | halo-note --cli open --trash

Shows the document in Halo notes, scrolled to the block REF names and with that
block selected (REF as `halo-note --cli read` takes it: #3~k7f2, #2.1 or a heading's
text), a folder's page (a top-level folder's name opens its own), or the
trash (after `halo-note --cli rm`, say). `halo-note --cli new … --open` opens what it made. Halo notes
is launched if it isn't running. It does not take the keyboard: Halo notes's
window comes up in front on a screen the user isn't working on (设置 › Agent
picks another screen, this one, or switching in the background), and the app
they are typing in keeps the keyboard. --focus switches to Halo notes; use it only
when the user asks to. It goes through a halonotes:// link, which only
navigates: it prints the link; --dry-run prints it without opening it. The
link goes to the installed Halo notes (a development preview does not take them). With
--library DIR, that folder must be open in Halo notes (`halo-note --cli folders add`).

  halo-note --cli open 工作/周报#风险
  halo-note --cli open --folder 工作/项目"),
    (&["duplicate", "cp"], "halo-note --cli duplicate ITEM [TITLE]

创建副本: a copy of the document (a 画板, a 数据库, a folder's 正文 too) or
the folder (FOLDER/, with all it holds) beside it, titled TITLE or \"<title> 副本\" as the app names it. Links inside the
copy still point where they pointed.

  halo-note --cli duplicate 工作/周报 \"周报 模板\""),
    (&["pin", "unpin"], "halo-note --cli pin ITEM… | halo-note --cli unpin ITEM…

添加到「置顶」/ 从「置顶」移除: the document or folder shows in the sidebar's 置顶
list (`ls --json` says `pinned`). The file itself is not touched.

  halo-note --cli pin 工作/周报"),
    (&["lock", "unlock"], "halo-note --cli lock ITEM… | halo-note --cli unlock ITEM…

锁定 / 解锁: a locked document is not edited, renamed, moved or put in the trash
(by Halo notes, halo-note --cli or an agent) until it is unlocked; writes fail with `locked`.
A locked folder (FOLDER/, a top-level one too) holds everything in it, what goes
in later too, and takes nothing new. The lock syncs; its files are marked
read-only (macOS: locked) for other programs. `ls --json` says `locked`.

  halo-note --cli lock 工作/合同
  halo-note --cli unlock 工作/"),
    (&["telemetry"], "halo-note --cli telemetry [on|off|status]

halo-note --cli counts how often its commands run: per day, how many ran and failed and
which commands (by name), under a random id for this computer. Never the
library, documents, titles or arguments. Finished days are sent once a day to
telemetry.halo.invalid, with halo-note-cli's version and the system (macos/windows, arm or
x86). `status` shows what is kept and waiting; `off` stops it and forgets the
id. Nothing is counted while DO_NOT_TRACK or HALO_NOTES_NO_TELEMETRY is set, in CI,
or while Settings › General › Anonymous usage statistics (设置 › 通用 › 匿名使用统计)
is off in Halo notes (untouched, it follows Check for updates automatically).

The reply may name the newest release; when it, or one Halo notes has downloaded,
is newer than this halo-note-cli, a line on stderr says so (a version once a day;
`halo-note --cli version` too). Off with HALO_NOTES_NO_UPDATE_NOTICE, and wherever counting is."),
    (&["guide", "skill"], "halo-note --cli guide [--compact]
halo-note --cli guide import [--in FOLDER] [--lang zh|en]

The full guide for agents: addressing, every command, the script API,
examples, and the pitfalls. Its first line is this halo-note-cli's version: it
matches this halo-note-cli; the agent skill (npx skills add
andritianaa/halo) carries the same guide as its reference.

`guide import` is Settings › About › Import the latest guide (设置 › 关于 ›
导入最新的开始指南): the Getting started guide (开始指南) that comes with this
version, as a new folder at the top of a top-level folder: \"Halo notes Guide\",
or \"Halo notes 指南\" in Chinese, numbered when the name is taken. Nothing there
is overwritten; pictures the library already has under another file of the
same name go to .assets/guides-2/ (and so on). --in picks the top-level folder
(default: the one Halo notes first put the guide in, else the first); --lang
the guide's language (default: Halo notes's, Chinese for 简体中文, else English).

  halo-note --cli guide import --in \"Halo notes Notes\" --lang en"),
];

pub fn of(cmd: Option<&str>) -> R<String> {
    let Some(c) = cmd else { return Ok(format!("{HELP}\n")) };
    COMMANDS.iter().find(|(names, _)| names.contains(&c) && (crate::sync_offered() || !names.iter().any(|n| matches!(*n, "sync" | "feishu")))).map(|(_, t)| format!("{t}\n"))
        .ok_or_else(|| fail("usage", format!("no command {c:?}")).hint("`halo-note --cli help` lists them"))
}
