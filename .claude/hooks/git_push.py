"""Exit status 0 if the Bash command of a PreToolUse hook input (stdin) runs
`git push`, else 1.

Heredoc bodies and quoted strings are left out first, so a commit message or
an echo that mentions git push is no push. A push is `git` (with options such
as `-C dir` before the subcommand) at the start of a command, followed by
`push`.
"""
import json
import re
import sys

HEREDOC = re.compile(r"<<-?\s*(['\"]?)([A-Za-z_][A-Za-z0-9_]*)\1")
QUOTED = re.compile(r"'[^']*'|\"(?:\\.|[^\"\\])*\"")
PUSH = re.compile(
    r"(?:^|[;&|(\n]|\$\()\s*(?:[A-Za-z_][A-Za-z0-9_]*=\S*\s+)*"
    r"git(?:\s+-[Cc]\s+\S+|\s+--?[\w-]+(?:=\S+)?)*\s+push\b"
)


def without_heredocs(command):
    lines, ends = [], []
    for line in command.split("\n"):
        if ends:
            if line.strip() == ends[0]:
                ends.pop(0)
            continue
        lines.append(line)
        ends.extend(match.group(2) for match in HEREDOC.finditer(line))
    return "\n".join(lines)


def is_push(command):
    return PUSH.search(QUOTED.sub(" ", without_heredocs(command))) is not None


if __name__ == "__main__":
    command = json.load(sys.stdin).get("tool_input", {}).get("command", "")
    sys.exit(0 if is_push(command) else 1)
