---
name: verify-in-app
description: Run Mind PKM on a virtual display, drive it with keys and clicks, and check its screenshots and the files it saved. Use when verifying application behavior or confirming a fix in the actual application (AGENTS.md, Verification), in a Claude Code cloud session or another environment without a desktop.
---

# Verify in the application

`tools/gui.sh` runs the application on Xvfb with settings of its own, drives it
with xdotool and takes screenshots. Look at every screenshot with the Read tool,
which shows the image. Run the commands from the repository root.

## Steps

1. Make a disposable document in a new directory, never in a document
   directory of the user's, and keep a copy to compare with:

   ```bash
   work=$(mktemp -d)
   tools/gui.sh sample "$work/check"     # Sample.mm, docs/Sample Page.md (BOM, CRLF)
   cp -r "$work/check" "$work/orig"
   ```

   Change the sample, or write pages of your own into `$work/check/docs`, when
   the check needs particular content.

2. Start the application with the map, or with a `.md` file for the page
   editor alone. `start` builds the application first, so it runs the code as
   it is now:

   ```bash
   tools/gui.sh start "$work/check/Sample.mm"
   tools/gui.sh shot "$work/1.png"
   ```

   The screen is 1280x900 with no window manager. Windows sit at the top left
   without title bars, so screen and window coordinates are the same. An
   editor window opens over the map window.

3. Do what a user would, and take a screenshot after each step that matters:

   ```bash
   tools/gui.sh click 198 135                       # coordinates from a screenshot
   tools/gui.sh xdo key F1                          # F1, ctrl+s, Return, Escape, End, ...
   tools/gui.sh xdo type --delay 50 'some text'
   tools/gui.sh xdo sleep 1                         # give the window time to update
   tools/gui.sh shot "$work/2.png"
   ```

   - Keys go to the window that last got the keyboard, not to the one under
     the pointer. `tools/gui.sh click` gives it to the window it clicks, as a
     window manager would. When a new window opens (F1 opens a page in an
     editor window), click into it before typing. Otherwise the keys go to the
     window behind it. A map window that says `saved Sample.mm` after Ctrl+S
     shows this happened.
   - `type` is reliable for ASCII. Put other text, such as Japanese, into the
     files beforehand.
   - Pass files on the command line rather than through File > Open: the
     system file dialog may not work on a virtual display.

4. Check what the application wrote, byte for byte where it matters: a page's
   BOM and line endings, the lines that were not edited, the map's XML.

   ```bash
   diff -r "$work/orig" "$work/check"
   head -c 3 "$work/check/docs/Sample Page.md" | od -An -tx1    # ef bb bf
   grep -c $'\r$' "$work/check/docs/Sample Page.md"             # CRLF lines kept
   ```

5. Check `tools/gui.sh log` for panics or errors, then stop:

   ```bash
   tools/gui.sh log
   tools/gui.sh stop
   ```

## Reporting

Say what you did in the application, what the screenshots showed and what the
files contained afterwards. If the application could not be run (a missing
tool, no window, a crash at start), say what prevented it, quote the end of
`tools/gui.sh log`, and say what was verified instead.
