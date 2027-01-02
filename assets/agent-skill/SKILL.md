---
name: mind-pkm
description: Search the notes and attachments of this Mind PKM document directory, list its tasks (ToDo, due today, past due, Next Steps of every page), add a task (a task page by default), and refresh ToDo on the map. Use for finding a note or what was written about something, for questions about tasks, todos and due dates, for "add a task" or "add this to my ToDo", and after removing or completing a Next Steps item.
---

# Mind PKM

Written by Mind PKM (PKM > Add / Update Claude Code Files) and replaced when the command is run again: put your own rules elsewhere. The format of the pages and the map is described in `.claude/rules/mind-pkm.md` in the document directory: read it before editing them, if it is not in your instructions already.

`scripts/mind_pkm.py` in this skill's directory needs Python 3.9 or later (`python3`, on Windows `python` or `py`) and nothing else. It finds the document directory and the map by where it is, so it can be run from anywhere:

```bash
python3 .claude/skills/mind-pkm/scripts/mind_pkm.py search KEYWORD...
python3 .claude/skills/mind-pkm/scripts/mind_pkm.py tasks
python3 .claude/skills/mind-pkm/scripts/mind_pkm.py add-task "TEXT" --page "PAGE"
python3 .claude/skills/mind-pkm/scripts/mind_pkm.py refresh
```

Results are JSON on standard output. An error is a message on standard error with exit code 1 (2: wrong arguments).

## search

Files whose text or name holds every keyword, those named so first, then the newest: `path`, `modified` and up to three `matches` with their line. Then read the pages that fit.

- `--scope pages` (default), `attachments` or `all`; `--limit N` (default 20).
- Keywords are found as they are written, ignoring case and full or half width. **Try other forms and synonyms** when a search finds too little: the stem of a verb or adjective, the other script or spelling, the English or local word.
- Text is searched in Markdown, text, CSV and current Office files (`.docx`, `.xlsx`, `.pptx`). PDF, images and older formats are found by name only: to look into one, open it. Mind PKM itself (F6) searches PDF text too.

## tasks

The sections of Mind PKM's Tasks view, with the pages as they are now:

- **ToDo**: what is to be done now, in the user's order; includes tasks added by hand that are in no page.
- **Due Today**, **Past Due**: tasks with a date that are not in ToDo.
- **Others**: the remaining Next Steps items and open task pages. It can be long: summarize it unless asked for all.

What is archived is left out (see `.claude/rules/mind-pkm.md`, Archiving). Each task has `text`, `due` (`yy/MM/dd`), `page`, and for a task page `status` and `parent`. `--done` lists finished task pages too. Nothing is written.

## add-task

Adds a new task. **A new task is a task page**, a page of its own, unless the user asks for a one-line item (a line of a checklist): then give `--item`.

```bash
python3 .claude/skills/mind-pkm/scripts/mind_pkm.py add-task "TEXT" [--page "PAGE"] [--todo] [--item]
```

- `TEXT` is the task's title and names its page. Characters a file name cannot have become spaces, and the full text is then kept in front of `## Journal` too. Start it with `yy/MM/dd` only when a due date was asked for: that becomes the page's `due`.
- `--page PAGE`: the page the task belongs to (its name without `.md`). Give it whenever there is one. The task page's node goes below that page's node; without `--page` it goes below `root > Tasks` and to the top of ToDo.
- `--todo`: at the top of ToDo too, when the user wants it on their ToDo. `add-todo` is short for `add-task --todo`.
- `--item`: a one-line task instead. With `--page` it is the first item of that page's Next Steps (the page needs a `### Next Steps` heading), and with `--todo` on ToDo too; without `--page` it is a line in ToDo alone.
- The result of a task page is `{"added": name, "page": "name.md"}`. Write what else is known about the task into that page, between the front matter and `## Journal`. An existing page is never overwritten: choose another title.
- Add only what the user asked for. Everything else in the map and the pages stays as it is.
- Mind PKM shows the task by itself when it has the map open. If the user has unsaved changes there, it asks which version to keep: tell them to save first or to choose Reload.

## refresh

```bash
python3 .claude/skills/mind-pkm/scripts/mind_pkm.py refresh [--dry-run]
```

Takes what is over out of `root > ToDo`, as Mind PKM does itself: the items `<task> (<page>)` whose task the page no longer lists, and the `Due Today` / `Past Due` nodes former versions made. Due tasks are not kept on the map: `tasks` reads them from the pages.

- Run it after you removed or completed a Next Steps item, and when asked to update or tidy up ToDo.
- Reword the ToDo node of an item before running it (`.claude/rules/mind-pkm.md`), or the item leaves ToDo.
- The result is `{"changed": true, "removed": [...]}`: tell the user what was removed. `--dry-run` only tells.

## Changing tasks

To complete, reword or move a task, follow `.claude/rules/mind-pkm.md` (a task page is completed in its front matter), or leave it to the user in Mind PKM.
