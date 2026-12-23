---
name: mind-pkm
description: Search the notes and attachments of this Mind PKM document directory, list its tasks (ToDo, due today, past due, Next Steps of every page), and add a task to ToDo. Use for finding a note or what was written about something, for questions about tasks, todos and due dates, and for "add this to my ToDo".
---

# Mind PKM

Written by Mind PKM (PKM > Add / Update CLAUDE.md) and replaced when the command is run again: put your own rules elsewhere. The format of the pages and the map is described in `CLAUDE.md` in the document directory.

`scripts/mind_pkm.py` in this skill's directory needs Python 3.9 or later (`python3`, on Windows `python` or `py`) and nothing else. It finds the document directory and the map by where it is, so it can be run from anywhere:

```bash
python3 .claude/skills/mind-pkm/scripts/mind_pkm.py search KEYWORD...
python3 .claude/skills/mind-pkm/scripts/mind_pkm.py tasks
python3 .claude/skills/mind-pkm/scripts/mind_pkm.py add-todo "TEXT" --page "PAGE"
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

Each task has `text`, `due` (`yy/MM/dd`), `page`, and for a task page `status` and `parent`. `--done` lists finished task pages too. Nothing is written.

## add-todo

Adds the task at the top of ToDo in the map.

- `--page PAGE`: the task belongs to that page (its name without `.md`). It becomes the first item of the page's Next Steps as well; without that, Mind PKM would drop it from ToDo.
- Start the text with `yy/MM/dd` only when a due date was asked for.
- Add only what the user asked for. Everything else in the map and the page stays as it is.
- Mind PKM shows the task by itself when it has the map open. If the user has unsaved changes there, it asks which version to keep: tell them to save first or to choose Reload.

To complete, reword or move a task, edit the page as `CLAUDE.md` describes, or leave it to the user in Mind PKM.
