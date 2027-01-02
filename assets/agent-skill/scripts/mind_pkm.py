#!/usr/bin/env python3
"""Search the documents of a Mind PKM document directory, list the tasks, add
one (a task page, or a line of Next Steps), and take what is over out of ToDo.
Results are printed as JSON.

This file is written by Mind PKM (PKM > Add / Update Claude Code Files) and replaced
when the command is run again. It needs Python 3.9 or later and nothing else.
"""

import argparse
import datetime
import json
import os
import random
import re
import stat
import sys
import tempfile
import time
import unicodedata
import zipfile
from pathlib import Path
from urllib.parse import quote, unquote

BOM = "\ufeff"
TODO, DUE_TODAY, PAST_DUE = "ToDo", "Due Today", "Past Due"
# The node under the root that holds the task pages of no page.
TASKS = "Tasks"
NEXT_STEPS = "### Next Steps"
MAX_ATTEMPTS = 5


class Failure(Exception):
    """What went wrong, as told to the user."""


# --- The map -----------------------------------------------------------------

TAG = re.compile(
    r"<!--.*?-->|<!\[CDATA\[(?P<cdata>.*?)\]\]>|<\?.*?\?>|<![^>]*>"
    r"|<(?P<close>/)?(?P<name>[^\s/>!?]+)(?P<attrs>(?:[^>\"']|\"[^\"]*\"|'[^']*')*?)(?P<empty>/)?>",
    re.S,
)
ATTRIBUTE = re.compile(r"([^\s=]+)\s*=\s*(?:\"([^\"]*)\"|'([^']*)')", re.S)
REFERENCE = re.compile(r"&(?:#x([0-9a-fA-F]+)|#([0-9]+)|(amp|lt|gt|quot|apos|nbsp));")
NAMED = {"amp": "&", "lt": "<", "gt": ">", "quot": '"', "apos": "'", "nbsp": " "}
BLOCKS = set("p div br li tr h1 h2 h3 h4 h5 h6 pre ul ol".split())


def unescape(text):
    if "&" not in text:
        return text

    def char(m):
        if m[3]:
            return NAMED[m[3]]
        code = int(m[1], 16) if m[1] else int(m[2])
        return chr(code) if code <= 0x10FFFF else "\ufffd"

    # Freeplane writes an emoji as two references, a surrogate pair.
    return REFERENCE.sub(char, text).encode("utf-16", "surrogatepass").decode("utf-16", "replace")


def escape(text):
    """An attribute's value as Freeplane writes it."""
    named = {"&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;"}
    return "".join(
        named.get(c) or (f"&#x{ord(c):x};" if c in "\n\r\t" or 0x7F <= ord(c) <= 0xFFFF else c) for c in text
    )


class Node:
    """A node, with where it is in the text of the file."""

    def __init__(self, attrs, parent, start, open_end, empty):
        self.parent, self.children = parent, []
        self.id, self.link = attrs.get("ID", ""), attrs.get("LINK") or None
        self.position = attrs.get("POSITION")
        # The value of the node attribute that archives.
        self.archived = ""
        self.text, self.localized = attrs.get("TEXT"), attrs.get("LOCALIZED_TEXT", "")
        self.start, self.open_end, self.empty = start, open_end, empty
        self.close_start = self.end = open_end

    def walk(self):
        stack = [self]
        while stack:
            node = stack.pop()
            yield node
            stack.extend(reversed(node.children))

    def ancestors(self):
        node = self.parent
        while node:
            yield node
            node = node.parent

    def child(self, text):
        return next((c for c in self.children if c.text == text), None)


class RichText:
    """The plain text of a node's HTML: blocks are lines, spaces collapse."""

    def __init__(self):
        self.out = ""

    def add(self, text):
        for c in text:
            if not c.isspace():
                self.out += c
            elif self.out and self.out[-1] not in " \n":
                self.out += " "

    def end_line(self):
        self.out = self.out.rstrip(" ")
        if self.out and not self.out.endswith("\n"):
            self.out += "\n"


def parse_map(text):
    """The root node of a map. A file that is cut off or no map is an error."""
    root, stack, rich, skipped, at = None, [], None, 0, 0
    for m in TAG.finditer(text):
        if rich and not skipped:
            rich.add(unescape(text[at : m.start()]) + (m["cdata"] or ""))
        at = m.end()
        name = m["name"]
        if not name:
            continue
        lower = name.lower()
        if m["close"]:
            if not stack or stack[-1][0] != name:
                raise Failure("not a complete map")
            _, node = stack.pop()
            if node:
                node.close_start, node.end = m.start(), m.end()
        elif name == "node" and (not stack or stack[-1][1] or stack[-1][0] == "map"):
            attrs = {k: unescape(a or b) for k, a, b in ATTRIBUTE.findall(m["attrs"])}
            parent = stack[-1][1] if stack else None
            node = Node(attrs, parent, m.start(), m.end(), bool(m["empty"]))
            if parent:
                parent.children.append(node)
            elif root is None:
                root = node
            if not m["empty"]:
                stack.append((name, node))
            continue
        elif not m["empty"]:
            stack.append((name, None))
        if name == "attribute" and not m["close"]:
            owner = stack[-1][1] if m["empty"] else (stack[-2][1] if len(stack) > 1 else None)
            attrs = {k: unescape(a or b) for k, a, b in ATTRIBUTE.findall(m["attrs"] or "")}
            if owner and attrs.get("NAME") == "archived":
                owner.archived = attrs.get("VALUE", "")
        if name == "richcontent" and not m["empty"]:
            kind = dict((k, a or b) for k, a, b in ATTRIBUTE.findall(m["attrs"] or "")).get("TYPE")
            owner = stack[-1][1] if m["close"] else (stack[-2][1] if len(stack) > 1 else None)
            if not m["close"] and kind == "NODE" and owner and owner.text is None:
                rich = RichText()
            elif m["close"] and rich:
                owner.text, rich = rich.out.strip(), None
        elif rich and lower in ("head", "style", "script") and not m["empty"]:
            skipped += -1 if m["close"] else 1
        elif rich and lower in BLOCKS:
            rich.end_line()
    if stack or root is None:
        raise Failure("not a complete map")
    for node in root.walk():
        if node.text is None:
            node.text = node.localized
    return root


def key(path):
    return os.path.normcase(os.path.normpath(path))


WINDOWS_PATH = re.compile(r"/?[A-Za-z]:[/\\]")


class Map:
    def __init__(self, path, doc_dir=None):
        self.path = os.path.abspath(path)
        try:
            self.raw = Path(self.path).read_bytes()
            self.source = self.raw.decode("utf-8")
            self.root = parse_map(self.source)
        except (OSError, UnicodeDecodeError, Failure) as e:
            raise Failure(f"{path}: {e}")
        self.dir = os.path.dirname(self.path)
        config = self.root.child("config")
        entry = config and config.child("docDirPath")
        self.declared = entry.children[0].text.strip() if entry and entry.children else ""
        self.doc_dir = doc_dir
        self.ids = {n.id: n for n in self.root.walk()}

    def declared_dir(self):
        """The directory the map names, which may be one of another machine."""
        return os.path.normpath(os.path.join(self.dir, self.declared))

    def link_file(self, node):
        """The file the node links directly, None for other links."""
        link = (node.link or "").strip()
        if not link or link.startswith("#"):
            return None
        scheme = re.match(r"([A-Za-z][A-Za-z0-9+.-]+):", link)
        if scheme:
            if scheme[1].lower() != "file":
                return None
            link = re.split(r"[?#]", link[5:], maxsplit=1)[0]
            host = re.match(r"//([^/]*)(.*)", link, re.S)
            if host:
                local = host[1].lower() in ("", "localhost")
                link = host[2] if local else link
        path = unquote(link)
        # The document directory as the map names it: this one, wherever it is.
        if WINDOWS_PATH.match(path) or os.path.isabs(path):
            plain = (path[1:] if WINDOWS_PATH.match(path) and path[0] == "/" else path).replace("\\", "/")
            declared = self.declared.replace("\\", "/").rstrip("/")
            if declared and plain.lower().startswith(declared.lower() + "/"):
                return os.path.normpath(os.path.join(self.doc_dir, plain[len(declared) + 1 :]))
            path = plain if WINDOWS_PATH.match(path) else path
        return os.path.normpath(os.path.join(self.dir, path))

    def linked_file(self, node):
        """The file the node links, through a linked node or directly."""
        target = self.ids.get(node.link[1:]) if node.link and node.link.startswith("#") else None
        return (target and self.link_file(target)) or self.link_file(node)

    def page_file(self, name):
        return os.path.join(self.doc_dir, name + ".md")


def find_map(doc_dir, given):
    if given:
        return Map(given, doc_dir)
    exact, other = [], []
    for directory in (doc_dir, os.path.dirname(doc_dir)):
        for path in sorted(Path(directory).glob("*.mm")):
            try:
                found = Map(path, doc_dir)
            except Failure:
                continue
            if not found.declared:
                continue
            if key(found.declared_dir()) == key(doc_dir):
                exact.append(found)
            elif not os.path.isdir(found.declared_dir()) and (
                directory == doc_dir or re.split(r"[/\\]", found.declared.rstrip("/\\"))[-1] == Path(doc_dir).name
            ):
                other.append(found)
    maps = exact or other
    if len(maps) == 1:
        return maps[0]
    if maps:
        raise Failure("several maps name this directory, choose one with --map: " + ", ".join(m.path for m in maps))
    raise Failure("no map names this directory: name it with --map")


# --- Pages -------------------------------------------------------------------


def inside(path, directory):
    """Whether the path is below the directory, without a link on the way."""
    real, path = os.path.realpath(directory), os.path.normpath(path)
    try:
        relative = os.path.relpath(path, directory)
    except ValueError:
        return False
    if relative == "." or relative.split(os.sep)[0] == "..":
        return False
    return key(os.path.realpath(path)) == key(os.path.join(real, relative))


def read_page(path):
    """A page's text without its byte-order mark, line endings as they are."""
    text = Path(path).read_bytes().decode("utf-8")
    return text[1:] if text.startswith(BOM) else text


def valid_name(name):
    device = re.fullmatch(r"(?i)con|prn|aux|nul|com[1-9]|lpt[1-9]", name.split(".")[0].rstrip(" "))
    return bool(name.strip()) and name not in (".", "..") and not device and not re.search(r'[\\/:*?"<>|\x00-\x1f\x7f-\x9f]', name)


def split_lines(text):
    """(start, content end, end) of each line."""
    lines, start = [], 0
    for raw in re.findall(r"[^\n]*\n|[^\n]+\Z", text):
        content = len(raw) - (2 if raw.endswith("\r\n") else 1 if raw.endswith("\n") else 0)
        lines.append((start, start + content, start + len(raw)))
        start += len(raw)
    return lines


def is_item(line):
    return line.startswith(("* ", "- ")) and len(line.encode("utf-16-le")) // 2 > 3


def next_steps(text):
    """The heading's line, the section's lines and the places of its items."""
    lines = split_lines(text)
    heading = next((i for i, (a, b, _) in enumerate(lines) if text[a:b] == NEXT_STEPS), None)
    if heading is None:
        return None
    section = []
    for line in lines[heading + 1 :]:
        if text[line[0]] == "#":
            break
        section.append(line)
    return lines[heading], section, [i for i, (a, b, _) in enumerate(section) if is_item(text[a:b])]


def items_of(text):
    found = next_steps(text)
    return [text[a + 2 : b] for a, b, _ in (found[1][i] for i in found[2])] if found else []


def with_first_item(text, item):
    """The text with a new item above the first one of Next Steps."""
    found = next_steps(text)
    if not found:
        return None
    heading, section, items = found
    at = items[0] if items else len(section)
    near = [section[i] for i in (at, at - 1) if 0 <= i < len(section)] + [heading]
    endings = [text[b:c] for _, b, c in near if c > b]
    ending = "\r\n" if endings and endings[0] == "\r\n" else "\n"
    marker = text[section[at][0] :][:2] if items else "* "
    offset = section[at][0] if at < len(section) else (section[-1][2] if section else heading[2])
    before, after = text[:offset], text[offset:]
    start = "" if before.endswith("\n") else ending
    return f"{before}{start}{marker}{item}{ending}{after}"


def front_matter(text, wanted):
    """The value of a key in the front matter, None without one."""
    lines = [text[a:b] for a, b, _ in split_lines(text)]
    if not lines or lines[0].rstrip() != "---":
        return None
    end = next((i for i, l in enumerate(lines[1:], 1) if l.rstrip() in ("---", "...")), None)
    for line in lines[1:end] if end else []:
        name, colon, value = line.partition(":")
        if not colon or name != wanted:
            continue
        value = value.strip()
        for quote in "\"'":
            if value.startswith(quote) and quote in value[1:]:
                return value[1 : value.index(quote, 1)]
        return re.split(r"(?:^|(?<=[ \t]))#", value, maxsplit=1)[0].rstrip() if "#" in value else value
    return None


def due_date(text):
    """The date a text starts with, a day past the month's end as its last."""
    m = re.match(r"([0-9]{2})/([0-9]{2})/([0-9]{2})", text)
    if not m or not (1 <= int(m[2]) <= 12 and 1 <= int(m[3]) <= 31):
        return None
    for day in range(int(m[3]), 0, -1):
        try:
            return datetime.date(2000 + int(m[1]), int(m[2]), day)
        except ValueError:
            pass


def is_set(value):
    """Whether a value of `archived` archives."""
    return value.strip().lower() not in ("", "false", "no")


class Page:
    def __init__(self, text):
        self.items = items_of(text)
        self.archived = is_set(front_matter(text, "archived") or "")
        status = front_matter(text, "status")
        self.is_task = status is not None
        status = (status or "").strip().lower()
        self.status = {"done": "done", "cancelled": "cancelled", "canceled": "cancelled"}.get(status, "open")
        due = front_matter(text, "due") or ""
        self.due = due if due_date(due) else None


# --- ToDo --------------------------------------------------------------------


def page_linked(pkm, file):
    """The page a linked file is."""
    name = os.path.basename(file)[:-3] if file and file.endswith(".md") else None
    return name if name and key(file) == key(pkm.page_file(name)) else None


class Reading:
    """The pages of a map, each read once."""

    def __init__(self, pkm):
        self.pkm, self.pages = pkm, {}
        self.linked = {id(n): f for n in pkm.root.walk() if (f := pkm.linked_file(n))}

    def page_at(self, path):
        if key(path) not in self.pages:
            try:
                self.pages[key(path)] = Page(read_page(path)) if inside(path, self.pkm.doc_dir) else None
            except (OSError, UnicodeDecodeError):
                self.pages[key(path)] = None
        return self.pages[key(path)]

    def is_page(self, node):
        file, page = self.linked.get(id(node)), self.pkm.page_file(node.text)
        return bool(file) and valid_name(node.text) and key(file) == key(page) and os.path.isfile(page)

    def holds_last_of_task(self, node):
        """Whether deleting the node would lose a task page: one in or below it
        that has no node outside ToDo."""
        todo = self.pkm.root.child(TODO)

        def is_last(n):
            if todo not in n.ancestors() or not self.is_page(n):
                return False
            others = (m for m in self.pkm.root.walk() if m.text == n.text and self.is_page(m))
            page = self.page_at(self.pkm.page_file(n.text))
            return all(todo in m.ancestors() for m in others) and bool(page) and page.is_task

        return any(is_last(n) for n in node.walk())

    def stale(self, node):
        """A child of ToDo the refresh deletes: a copy whose item is gone."""
        name = page_linked(self.pkm, self.pkm.link_file(node))
        if not name or not inside(self.pkm.page_file(name), self.pkm.doc_dir):
            return False
        page = self.page_at(self.pkm.page_file(name))
        if page and page.is_task and node.text == name:
            return False
        gone = not page or all(f"{i} ({name})" != node.text for i in page.items)
        return gone and not self.holds_last_of_task(node)


# Former versions collected the due items in these children of ToDo.
def is_due_collection(node):
    return node.text in (DUE_TODAY, PAST_DUE)


def is_collected_copy(pkm, node):
    """What they put there: a copy of an item with nothing below it."""
    name = page_linked(pkm, pkm.link_file(node))
    return bool(name) and not node.children and node.text.endswith(f" ({name})")


def is_former_collection(pkm, node):
    """One that holds nothing of the user's: the refresh removes it whole."""
    return is_due_collection(node) and all(is_collected_copy(pkm, c) for c in node.children)


def outdated_nodes(pkm):
    """The nodes the refresh of the application takes out of ToDo."""
    todo = pkm.root.child(TODO)
    reading = Reading(pkm)
    dropped = []
    for node in todo.children if todo else []:
        if reading.stale(node):
            dropped.append(node)
        elif is_due_collection(node):
            copies = [c for c in node.children if is_collected_copy(pkm, c)]
            dropped += [node] if len(copies) == len(node.children) else copies
    return dropped


# --- tasks -------------------------------------------------------------------


def task(text, due=None, page=None, status=None, parent=None):
    return {"text": text, "due": due, "page": page, "status": status, "parent": parent}


def dated_task(text, page):
    dated = due_date(text)
    return task(text[8:].lstrip(), text[:8], page) if dated else task(text, None, page)


def list_tasks(pkm, show_done, today):
    """The sections of the Tasks view, with the pages as they are now."""
    reading = Reading(pkm)
    page_at, is_page = reading.page_at, reading.is_page
    todo = pkm.root.child(TODO)
    below_todo = {id(n) for n in todo.walk()} - {id(todo)} if todo else set()

    page_nodes = [n for n in pkm.root.walk() if is_page(n) and page_at(pkm.page_file(n.text))]
    page_ids = {id(n) for n in page_nodes}

    # The nodes left out of the lists: archived, themselves or with one above
    # them, but for open task pages; all below a folder `archive`.
    out, walk = set(), [(pkm.root, False, False)]
    while walk:
        node, above, in_folder = walk.pop()
        in_folder = in_folder or node.text.lower() == "archive"
        page = page_at(pkm.page_file(node.text)) if is_page(node) else None
        own = is_set(node.archived) or bool(page and page.archived)
        open_task = not own and bool(page) and page.is_task and page.status == "open"
        left = in_folder or (not open_task and (own or above))
        if left:
            out.add(id(node))
        walk.extend((child, left, in_folder) for child in node.children)
    names = list(dict.fromkeys(n.text for n in page_nodes))
    page_of = {name: page_at(pkm.page_file(name)) for name in names}
    in_todo_links = {key(f) for n in (todo.children if todo else []) if (f := pkm.link_file(n))}

    # Task pages, with the page their node is below.
    task_pages = []
    for name in names:
        nodes = [n for n in page_nodes if n.text == name and id(n) not in out]
        if not page_of[name].is_task or not nodes:
            continue
        outside = next((n for n in nodes if id(n) not in below_todo), None)
        parent = outside and next((a.text for a in outside.ancestors() if id(a) in page_ids), None)
        in_todo = key(pkm.page_file(name)) in in_todo_links
        task_pages.append((name, page_of[name], None if parent == name else parent, in_todo))
    by_name = {t[0]: t for t in task_pages}

    def of_page(entry):
        name, page, parent, _ = entry
        return task(name, page.due, name, page.status, parent)

    def origin(node):
        """The page and item a ToDo item is a copy of."""
        name = page_linked(pkm, pkm.link_file(node))
        suffix = f" ({name})"
        return (name, node.text[: -len(suffix)]) if name and node.text.endswith(suffix) else None

    def of_node(node):
        copied = origin(node)
        if copied:
            return dated_task(copied[1], copied[0])
        name = page_linked(pkm, pkm.linked_file(node))
        if name in by_name:
            _, page, parent, _ = by_name[name]
            return task(node.text, page.due, name, page.status, parent)
        return dated_task(node.text, name)

    def due_pages(wanted):
        return [of_page(t) for t in task_pages if t[1].status == "open" and not t[3] and wanted(t[1].due)]

    nodes = [n for n in page_nodes if id(n) not in out]
    outside = dict.fromkeys(n.text for n in nodes if id(n) not in below_todo)
    only_todo = dict.fromkeys(n.text for n in nodes if id(n) in below_todo and n.text not in outside)
    shown_names = {**outside, **only_todo}

    sections, listed = [], set()
    if todo:
        own = [n for n in todo.children if not is_former_collection(pkm, n) and not reading.stale(n)]
        texts = {(n.text, key(f)) for n in own if (f := pkm.link_file(n))}
        listed = {o for n in own if (o := origin(n))}
        due_today, past_due = [], []
        for name in shown_names:
            for item in page_of[name].items:
                due = due_date(item)
                if due and due <= today and (f"{item} ({name})", key(pkm.page_file(name))) not in texts:
                    (due_today if due == today else past_due).append(dated_task(item, name))
                    listed.add((name, item))
        due_today += due_pages(lambda due: due and due_date(due) == today)
        past_due += due_pages(lambda due: due and due_date(due) < today)
        past_due.sort(key=lambda t: due_date(t["due"]), reverse=True)
        sections = [(TODO, [of_node(n) for n in own]), (DUE_TODAY, due_today), (PAST_DUE, past_due)]

    def shown(entry):
        _, page, _, in_todo = entry
        is_open = page.status == "open"
        return (show_done or is_open) and not in_todo and not (is_open and page.due and due_date(page.due) <= today)

    # An archived page gives no items, but still heads the task pages below it.
    parents = {t[2] for t in task_pages if t[2]}
    others = []
    for name in [*outside, *(n for n in names if n in parents and n not in shown_names), *only_todo]:
        items = page_of[name].items if name in shown_names else []
        others += [dated_task(i, name) for i in items if (name, i) not in listed]
        others += [of_page(t) for t in task_pages if t[2] == name and shown(t)]
    others += [of_page(t) for t in task_pages if t[2] is None and shown(t)]
    return sections + ([("Others", others)] if others else [])


# --- add-task ----------------------------------------------------------------


def replace_file(path, data):
    """Replaces the file at once, so that no one reads half of it."""
    handle, staged = tempfile.mkstemp(dir=os.path.dirname(path), prefix=".mind-pkm-", suffix=".tmp")
    try:
        with os.fdopen(handle, "wb") as f:
            f.write(data)
            f.flush()
            os.fsync(f.fileno())
        os.chmod(staged, stat.S_IMODE(os.stat(path).st_mode))
        os.replace(staged, path)
    except BaseException:
        os.unlink(staged)
        raise


def link_to(path, base):
    try:
        link = os.path.relpath(path, base).replace(os.sep, "/")
    except ValueError:  # another drive
        link = "file:/" + path.replace(os.sep, "/")
    return quote(link, safe="!$&'()*+,/:;=@~")


def shape(root, left_out=()):
    """What the nodes of a map say, without those left out."""
    gone = {id(n) for top in left_out for n in top.walk()}
    return [(n.id, n.text, n.link, n.parent and n.parent.id) for n in root.walk() if id(n) not in gone]


def add_nodes(pkm, places, dropped=()):
    """The map's text with new nodes, without the nodes dropped. A place is a
    parent, whether the node is to be its first child rather than its last, and
    the (text, link) of the node, each further one below the one before."""
    source = pkm.source
    eol = "\r\n" if re.match(r"[^\n]*\r\n", source) else "\n"
    newline = re.compile(r"\r?\n")
    now = str(int(time.time() * 1000))
    edits, added, ids = [], [], set(pkm.ids)
    # A child of the root goes to the right side, written as the map does.
    new_style = any(n.position in ("top_or_left", "bottom_or_right") for n in pkm.root.children)
    side = "bottom_or_right" if new_style else "right"

    def node_text(chain, below_root):
        (text, link), rest = chain[0], chain[1:]
        new_id = next(i for i in iter(lambda: f"ID_{random.randint(1, 2**31 - 2)}", None) if i not in ids)
        ids.add(new_id)
        attrs = [("TEXT", text), ("ID", new_id), ("CREATED", now), ("MODIFIED", now)]
        attrs += [("POSITION", side)] if below_root else []
        attrs += [("LINK", link)] if link else []
        opened = "<node " + " ".join(f'{k}="{escape(v)}"' for k, v in attrs)
        if not rest:
            return f"{opened}/>{eol}", new_id
        return f"{opened}>{eol}{node_text(rest, False)[0]}</node>{eol}", new_id

    for parent, first, chain in places:
        line, new_id = node_text(chain, parent is pkm.root)
        added.append(new_id)
        if parent.empty:
            opened = source[parent.start : parent.open_end - 2].rstrip()
            edits.append((parent.start, parent.open_end, f"{opened}>{eol}{line}</node>"))
            continue
        if not parent.children:
            at = parent.close_start
        elif first:
            at = parent.children[0].start
        else:
            after = newline.match(source, parent.children[-1].end)
            at = after.end() if after else parent.children[-1].end
        edits.append((at, at, line))
    for node in dropped:
        after = newline.match(source, node.end)
        edits.append((node.start, after.end() if after else node.end, ""))
    for start, end, replacement in sorted(edits, reverse=True):
        source = source[:start] + replacement + source[end:]
    # Read back: the new nodes are where they belong, and nothing else changed.
    root = parse_map(source)
    by_id = {n.id: n for n in root.walk()}
    new = [by_id[i] for i in added]
    for node, (parent, first, chain) in zip(new, places):
        siblings = node.parent.children
        placed = node.parent.id == parent.id and siblings[0 if first else -1] is node
        below = list(node.walk())
        if not placed or [(n.text, n.link) for n in below] != list(chain):
            raise Failure("the map could not be changed safely, nothing was written")
    if shape(root, new) != shape(pkm.root, dropped):
        raise Failure("the map could not be changed safely, nothing was written")
    return source


def write_map(pkm, source):
    """Writes the map unless it changed since it was read."""
    if Path(pkm.path).read_bytes() != pkm.raw:
        return False
    replace_file(pkm.path, source.encode("utf-8"))
    return True


MAP_KEEPS_CHANGING = "the map file keeps being changed by another application"


def todo_of(pkm):
    todo = pkm.root.child(TODO)
    if not todo:
        raise Failure("ToDo node is missing.")
    return todo


def page_of(doc_dir, page):
    """The file of an existing page."""
    file = os.path.join(doc_dir, page + ".md")
    if not valid_name(page) or not os.path.isfile(file) or not inside(file, doc_dir):
        raise Failure(f"there is no page {page}")
    return file


def add_next_step(file, page, text):
    """Makes the text the first item of the page's Next Steps; False when it is one."""
    original = Path(file).read_bytes().decode("utf-8")
    mark = BOM if original.startswith(BOM) else ""
    if text in items_of(original[len(mark) :]):
        return False
    changed = with_first_item(original[len(mark) :], text)
    if changed is None:
        raise Failure(f"{page} has no Next Steps heading.")
    replace_file(file, (mark + changed).encode("utf-8"))
    return True


def add_item(open_map, text, page):
    """A one-line task at the top of ToDo, and of the page's Next Steps."""
    for _ in range(MAX_ATTEMPTS):
        pkm = open_map()
        todo = todo_of(pkm)
        added, link = text, None
        if page is not None:
            file = page_of(pkm.doc_dir, page)
            added, link = f"{text} ({page})", link_to(file, pkm.dir)

            files = (pkm.link_file(n) for n in todo.children if n.text == added)
            if any(f and key(f) == key(file) for f in files):
                raise Failure(f"ToDo has the task already: {added}")
        source = add_nodes(pkm, [(todo, True, [(added, link)])])
        if page is not None:
            # The page first: a ToDo item missing there is dropped by Mind PKM.
            add_next_step(file, page, text)
        if write_map(pkm, source):
            return added
    raise Failure(MAP_KEEPS_CHANGING)


def page_name_for(title):
    """The name of a page for a task's title, as Convert to Task Page proposes it."""
    cleaned = "".join(" " if c in '\\/:*?"<>|' or unicodedata.category(c) == "Cc" else c for c in title)
    return cleaned.strip()[:80].strip()


def task_page(text, today):
    """The name and the content of the task page the application would make of the text."""
    due = due_date(text)
    title = text[8:].lstrip() if due else text
    name = page_name_for(title)
    if not valid_name(name):
        raise Failure(f"no page can be named after the task: {text}")
    front = "status: open\r\n" + (f"due: {due:%y/%m/%d}\r\n" if due else "")
    notes = f"* {title}\r\n\r\n" if title != name else ""
    body = f"{notes}## Journal\r\n\r\n### {today:%y/%m/%d}\r\n\r\n* \r\n"
    return name, f"{BOM}---\r\n{front}---\r\n{body}"


def page_node(pkm, page):
    """The node of the page: one outside ToDo if there is one."""
    wanted = key(pkm.page_file(page))
    nodes = [n for n in pkm.root.walk() if n.text == page and (f := pkm.linked_file(n)) and key(f) == wanted]
    todo = pkm.root.child(TODO)
    outside = next((n for n in nodes if todo not in n.ancestors()), None)
    return outside or next(iter(nodes), None)


def create_page(doc_dir, name, content, made):
    """Writes a new page with its assets directory, noting in `made` what to take back."""
    file, assets = os.path.join(doc_dir, name + ".md"), os.path.join(doc_dir, name + ".assets")
    if os.path.lexists(file):
        raise Failure(f"page file already exists: {name}.md")
    if os.path.lexists(assets):
        raise Failure(f"page assets directory already exists: {name}.assets")
    os.mkdir(assets)
    made.append((os.rmdir, assets))
    with open(file, "xb") as f:
        made.append((os.unlink, file))
        f.write(content.encode("utf-8"))


def tasks_place(pkm, chain):
    """Where nodes go below root > Tasks, made when missing."""
    tasks = pkm.root.child(TASKS)
    return (tasks, False, chain) if tasks else (pkm.root, False, [(TASKS, None), *chain])


def add_task_page(open_map, text, page, on_todo):
    """A task page, its node below the page's node; without a page, below
    root > Tasks and at the top of ToDo."""
    name, content = task_page(text, datetime.date.today())
    made = []
    try:
        for _ in range(MAX_ATTEMPTS):
            pkm = open_map()
            places = []
            node = (name, link_to(pkm.page_file(name), pkm.dir))
            if page is not None:
                file = page_of(pkm.doc_dir, page)
                parent = page_node(pkm, page)
                if not parent:
                    raise Failure(f"no node of the page on the map: {page}")
                if pkm.root.child(TODO) in parent.ancestors():
                    # The page is in ToDo alone: below a node of its own.
                    places.append(tasks_place(pkm, [(page, link_to(file, pkm.dir)), node]))
                else:
                    places.append((parent, False, [node]))
            else:
                todo_of(pkm)
                places.append(tasks_place(pkm, [node]))
            if page is None or on_todo:
                places.append((todo_of(pkm), True, [node]))
            source = add_nodes(pkm, places)
            # The page first: a node without its file makes no task.
            if not made:
                create_page(pkm.doc_dir, name, content, made)
            if write_map(pkm, source):
                made.clear()
                return name
        raise Failure(MAP_KEEPS_CHANGING)
    finally:
        for remove, path in reversed(made):
            remove(path)


def add_task(open_map, doc_dir, text, page, on_todo, item):
    """What was added, as printed."""
    if "\n" in text or "\r" in text or not (text and (not item or is_item("* " + text))):
        raise Failure("the text of a task is one line that is not empty")
    if not item:
        name = add_task_page(open_map, text, page, on_todo)
        return {"added": name, "page": name + ".md"}
    if page is None or on_todo:
        return {"added": add_item(open_map, text, page)}
    if not add_next_step(page_of(doc_dir, page), page, text):
        raise Failure(f"{page} has the task already: {text}")
    return {"added": text}


# --- refresh -----------------------------------------------------------------


def refresh(open_map, dry_run):
    """Takes what is over out of ToDo; what was removed, as printed."""
    for _ in range(MAX_ATTEMPTS):
        pkm = open_map()
        dropped = outdated_nodes(pkm)
        if dry_run or not dropped or write_map(pkm, add_nodes(pkm, [], dropped)):
            return {"changed": bool(dropped), "removed": [n.text for n in dropped]}
    raise Failure(MAP_KEEPS_CHANGING)


# --- search ------------------------------------------------------------------

TEXT_FILES = (".md", ".markdown", ".txt", ".csv")
# The parts of an Office file, its text elements, and what ends a line.
OFFICE = {
    ".docx": (r"word/(document|header\d*|footer\d*)\.xml", "w:t", "w:p|w:tab|w:br"),
    ".xlsx": (r"xl/(sharedStrings|workbook|worksheets/.*)\.xml", "t|v", "si|row"),
    ".pptx": (r"ppt/(slides/slide|notesSlides/).*\.xml", "a:t", "a:p"),
}
MAX_PART = 50_000_000
MAX_MATCHES = 3
CONTEXT = 80


def fold(text):
    return unicodedata.normalize("NFKC", text).casefold()


def text_of(path):
    """The searchable text of a file; "" when it has none."""
    kind = os.path.splitext(path)[1].lower()
    try:
        if kind in TEXT_FILES:
            return Path(path).read_bytes().decode("utf-8", "replace").lstrip(BOM)
        if kind not in OFFICE:
            return ""
        parts, texts, breaks = OFFICE[kind]
        token = re.compile(rf"<(?:{texts})(?:\s[^>]*)?>([^<]*)</|</?(?:{breaks})(?:\s[^>]*)?/?>")
        out = []
        with zipfile.ZipFile(path) as archive:
            for info in archive.infolist():
                if re.fullmatch(parts, info.filename) and info.file_size <= MAX_PART:
                    xml = archive.read(info).decode("utf-8", "replace")
                    out += ["\n" if m[1] is None else unescape(m[1]) + (" " if kind == ".xlsx" else "") for m in token.finditer(xml)]
                    out.append("\n")
        return "".join(out)
    except (OSError, zipfile.BadZipFile, RuntimeError, NotImplementedError, ValueError, EOFError):
        return ""


def documents(doc_dir):
    """Every file with its path below the directory; no dot-directories, no links."""
    for directory, folders, files in os.walk(doc_dir):
        folders[:] = sorted(f for f in folders if not f.startswith(".") and inside(os.path.join(directory, f), doc_dir))
        for name in sorted(files):
            path = os.path.join(directory, name)
            if inside(path, doc_dir) and os.path.isfile(path):
                yield path, os.path.relpath(path, doc_dir).replace(os.sep, "/")


def matches(text, words):
    """The first lines holding a word, cut around it."""
    found = []
    for number, line in enumerate(text.splitlines(), 1):
        folded = fold(line)
        at = min((i for w in words if (i := folded.find(w)) >= 0), default=None)
        if at is None:
            continue
        start = max(0, min(at, len(line)) - CONTEXT)
        cut = line[start : at + 2 * CONTEXT]
        cut = ("…" if start else "") + cut.strip() + ("…" if at + 2 * CONTEXT < len(line) else "")
        found.append({"line": number, "text": cut})
        if len(found) == MAX_MATCHES:
            break
    return found


def search(doc_dir, keywords, scope, limit):
    """Files with every keyword in the text or name: names first, then the newest."""
    words = [fold(w) for k in keywords for w in k.split()]
    if not words:
        raise Failure("search needs a keyword")
    hits = []
    for path, relative in documents(doc_dir):
        is_page = relative.endswith(".md") and not any(p.endswith(".assets") for p in relative.split("/")[:-1])
        if scope != "all" and is_page != (scope == "pages"):
            continue
        name = fold(os.path.basename(path))
        named = all(w in name for w in words)
        text = text_of(path)
        folded = fold(text)
        if not named and not all(w in name or w in folded for w in words):
            continue
        modified = os.stat(path).st_mtime
        when = datetime.datetime.fromtimestamp(modified).astimezone().isoformat(timespec="seconds")
        hits.append((named, modified, {"path": relative, "modified": when, "matches": matches(text, words)}))
    hits.sort(key=lambda h: h[:2], reverse=True)
    return [h[2] for h in hits[:limit]]


# --- The command line --------------------------------------------------------


def lines_of(values):
    return "[" + ",\n".join(values) + "]"


def dump(value):
    return json.dumps(value, ensure_ascii=False)


def limit(text):
    number = int(text)
    if not 1 <= number <= 1000:
        raise ValueError
    return number


def main():
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", newline="\n")
    # <document directory>/.claude/skills/mind-pkm/scripts/mind_pkm.py
    here = Path(os.path.abspath(__file__)).parents
    own = str(here[4]) if len(here) > 4 and here[3].name == ".claude" else None

    common = argparse.ArgumentParser(add_help=False, allow_abbrev=False)
    common.add_argument("--dir", default=own, help="the document directory (default: the one this skill is in)")
    on_map = argparse.ArgumentParser(add_help=False, allow_abbrev=False)
    on_map.add_argument("--map", help="the map (default: the .mm file in or next to the directory that names it)")
    parser = argparse.ArgumentParser(description="Search a Mind PKM document directory, list and add its tasks, refresh ToDo.")
    commands = parser.add_subparsers(dest="command", required=True)
    find = commands.add_parser("search", parents=[common], allow_abbrev=False, help="files with every keyword")
    find.add_argument("keywords", nargs="+")
    find.add_argument("--scope", choices=["pages", "attachments", "all"], default="pages")
    find.add_argument("--limit", type=limit, default=20, help="1 to 1000 (default: 20)")
    listing = commands.add_parser("tasks", parents=[common, on_map], allow_abbrev=False, help="ToDo, due and other tasks")
    listing.add_argument("--done", action="store_true", help="with the finished task pages")
    clearing = commands.add_parser("refresh", parents=[common, on_map], allow_abbrev=False, help="take what is over out of ToDo")
    clearing.add_argument("--dry-run", action="store_true", help="only tell what would be removed")
    for command, about in (("add-task", "a new task: a task page"), ("add-todo", "add-task --todo")):
        adding = commands.add_parser(command, parents=[common, on_map], allow_abbrev=False, help=about)
        adding.add_argument("text")
        adding.add_argument("--page", help="the page it belongs to")
        adding.add_argument("--item", action="store_true", help="a line of the page's Next Steps, not a task page")
        if command == "add-task":
            adding.add_argument("--todo", action="store_true", help="at the top of ToDo too (always so without --page)")
        else:
            adding.set_defaults(todo=True)
    args = parser.parse_args()

    if not args.dir:
        parser.error("--dir is needed when the script is not in the document directory")
    try:
        doc_dir = os.path.abspath(args.dir)
        if not os.path.isdir(doc_dir):
            raise Failure(f"{args.dir}: not a directory")
        if args.command == "search":
            print(lines_of(dump(h) for h in search(doc_dir, args.keywords, args.scope, args.limit)))
        elif args.command == "tasks":
            sections = list_tasks(find_map(doc_dir, args.map), args.done, datetime.date.today())
            print(lines_of(f'{{"section": {dump(n)}, "tasks": {lines_of(map(dump, t))}}}' for n, t in sections))
        elif args.command == "refresh":
            print(dump(refresh(lambda: find_map(doc_dir, args.map), args.dry_run)))
        else:
            open_map = lambda: find_map(doc_dir, args.map)
            print(dump(add_task(open_map, doc_dir, args.text.strip(), args.page, args.todo, args.item)))
    except (Failure, OSError, UnicodeDecodeError) as e:
        print(f"mind_pkm.py: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
