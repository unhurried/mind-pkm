# Design

## Context

Add / Update CLAUDE.md writes one file after asking when it differs. The rules the commands need (links, Next Steps, the sections of the Tasks view) are in Rust.

## Goals / Non-Goals

**Goals:** the same three commands wherever the document directory is, without anything to install but Python.

**Non-Goals:** the full-text index, Japanese morphology and PDF text in the script; completing or editing tasks; skill directories of other agents.

## Decisions

- **Python, standard library only**, 3.9 or later: it is there on the machines agents run on, and one text file can be read before it is trusted.
- **Where it works:** the script takes the document directory from its own place, and the map from the `.mm` files in and next to it that name the directory, first one that names this very path, else one that names a path missing here. Several are an error. A link below the path the map names is taken as one below this directory.
- **Changing the map as text.** The script finds the places of the nodes with a small scanner and inserts one line (and takes out the copy under Due Today / Past Due, as the application does), so every other byte stays, whatever wrote the map. It reads the result back and compares all other nodes before writing. The file is replaced at once, after checking that it is still what was read; otherwise it starts again.
- **Rules in two languages** are kept the same by `tests/agent_skill.rs`: the script and the application work on the same documents, and the task lists, the changed map and the changed page must be equal.
- **Search reads every file** each time: about 300 pages take well under a second, and there is no index to keep. `SKILL.md` tells the agent to try other forms of a word.
- **One question for all files.** Missing files alone are written without a question; when a file differs, the question names what is replaced, and No writes nothing at all.

Alternative: a skill that calls the executable. Rejected: it does not run where the agents do.

## Risks / Trade-offs

- A skill of an earlier version stays until the command is run again.
- On Windows, Python may be missing; the agent then works by the rules in `CLAUDE.md`.
