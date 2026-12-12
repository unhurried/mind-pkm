#!/usr/bin/env bash
# Runs Mind PKM on a virtual X display, for checking the application where there
# is no desktop (Claude Code cloud sessions, containers), and drives and
# photographs it there.
#
#   tools/gui.sh sample DIR        a disposable map DIR/Sample.mm with its
#                                  document directory DIR/docs and a page
#   tools/gui.sh start [ARGS...]   build, start the app with ARGS (a .mm or .md
#                                  file) and wait for its window
#   tools/gui.sh click X Y [BTN]   click there, giving that window the keyboard
#   tools/gui.sh focus             give the keyboard to the window under the pointer
#   tools/gui.sh xdo ARGS...       xdotool on the display, e.g. `key ctrl+s`,
#                                  `type 'text'`, `sleep 0.5`
#   tools/gui.sh shot FILE.png     a screenshot of the display
#   tools/gui.sh log               what the application printed
#   tools/gui.sh stop              stop the application and its display
#
# Without DISPLAY, Xvfb provides a 1280x900 screen with no window manager:
# windows sit at the top left, without title bars, and the keyboard stays with
# a window until another is given it (click, focus). The app gets settings, cache
# and trash directories of its own (XDG_*_HOME in the state directory), so it
# neither reads nor changes the settings of other runs; they last until the
# state directory, MIND_PKM_GUI_DIR (default $TMPDIR/mind-pkm-gui), is removed.
# ICED_BACKEND defaults to tiny-skia: the GPU backend can show a blank window
# on a virtual display. MIND_PKM_GUI_BIN runs that executable instead of
# building target/debug/mind-pkm.
set -euo pipefail

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
state=${MIND_PKM_GUI_DIR:-${TMPDIR:-/tmp}/mind-pkm-gui}
mkdir -p "$state"

die() { echo "gui: $*" >&2; exit 1; }
alive() { [ -f "$state/$1.pid" ] && kill -0 "$(cat "$state/$1.pid")" 2>/dev/null; }
display() { [ -f "$state/display" ] || die "not started (tools/gui.sh start)"; cat "$state/display"; }
need() {
  for tool in "$@"; do
    command -v "$tool" >/dev/null 2>&1 ||
      die "$tool is missing (cloud sessions get it from the SessionStart hook; elsewhere apt-get install xvfb xdotool imagemagick libxcursor1 libxkbcommon-x11-0)"
  done
}
stop_pid() {
  local name=$1 pid
  alive "$name" || { rm -f "$state/$name.pid"; return 0; }
  pid=$(cat "$state/$name.pid")
  kill "$pid" 2>/dev/null || true
  for _ in $(seq 50); do kill -0 "$pid" 2>/dev/null || break; sleep 0.1; done
  kill -9 "$pid" 2>/dev/null || true
  rm -f "$state/$name.pid"
}

# Gives the keyboard to the window under the pointer, as a window manager
# would on a click.
focus_pointer() {
  local d WINDOW=
  d=$(display)
  eval "$(DISPLAY=$d xdotool getmouselocation --shell)"
  # Over no window, the pointer is over the root window (depth 0).
  if [ -z "$WINDOW" ] || [ "$WINDOW" = "$(DISPLAY=$d xdotool search --maxdepth 0 --name '' 2>/dev/null | head -n 1)" ]; then
    die "no window under the pointer"
  fi
  DISPLAY=$d xdotool windowfocus --sync "$WINDOW"
}

start_display() {
  if [ -n "${DISPLAY:-}" ]; then
    echo "$DISPLAY" > "$state/display"
    return
  fi
  if alive xvfb && [ -f "$state/display" ]; then return; fi
  need Xvfb
  rm -f "$state/display" "$state/displayfd"
  setsid Xvfb -displayfd 3 -screen 0 1280x900x24 -nolisten tcp \
    3>"$state/displayfd" </dev/null >"$state/xvfb.log" 2>&1 &
  echo $! > "$state/xvfb.pid"
  for _ in $(seq 100); do
    [ -s "$state/displayfd" ] && break
    alive xvfb || die "Xvfb did not start: $(cat "$state/xvfb.log")"
    sleep 0.1
  done
  [ -s "$state/displayfd" ] || die "Xvfb did not report a display"
  echo ":$(tr -d '[:space:]' < "$state/displayfd")" > "$state/display"
}

case ${1:-} in
  sample)
    dir=${2:?usage: tools/gui.sh sample DIR}
    if [ -e "$dir" ] && [ -n "$(ls -A "$dir")" ]; then die "$dir is not empty: give a new directory"; fi
    mkdir -p "$dir/docs"
    # As Freeplane and Mind PKM write maps: the document directory relative to
    # the map, links percent-encoded.
    cat > "$dir/Sample.mm" <<'XML'
<map version="freeplane 1.11.1">
<!--To view this file, download free mind mapping software Freeplane from https://www.freeplane.org -->
<node TEXT="Sample" ID="ID_1">
<node TEXT="config" POSITION="right" ID="ID_2">
<node TEXT="docDirPath" ID="ID_3">
<node TEXT="docs" ID="ID_4"/>
</node>
</node>
<node TEXT="ToDo" POSITION="right" ID="ID_5"/>
<node TEXT="Sample Page" POSITION="right" ID="ID_6" LINK="docs/Sample%20Page.md"/>
</node>
</map>
XML
    # A page as pages are: UTF-8 with a BOM, here with CRLF line endings, so
    # that a check can see both kept.
    {
      printf '\xef\xbb\xbf'
      printf '%s\r\n' '# Sample Page' '' 'A paragraph with **bold** text and a [link](https://example.com).' '' \
        '- item one' '- item two' '' '| a | b |' '|---|---|' '| 1 | 2 |' '' '### Next Steps' '' '- first step'
    } > "$dir/docs/Sample Page.md"
    echo "map: $dir/Sample.mm"
    echo "page: $dir/docs/Sample Page.md"
    ;;
  start)
    shift
    need xdotool
    alive app && die "already running (tools/gui.sh stop first)"
    bin=${MIND_PKM_GUI_BIN:-}
    if [ -z "$bin" ]; then
      (cd "$repo" && cargo build --locked -q) >&2
      target=${CARGO_TARGET_DIR:-target}
      case $target in /*) ;; *) target=$repo/$target ;; esac
      bin=$target/debug/mind-pkm
    fi
    start_display
    d=$(display)
    home=$state/home
    mkdir -p "$home/config" "$home/cache" "$home/data" "$home/runtime"
    chmod 700 "$home/runtime"
    DISPLAY=$d XDG_CONFIG_HOME=$home/config XDG_CACHE_HOME=$home/cache XDG_DATA_HOME=$home/data \
      XDG_RUNTIME_DIR=$home/runtime ICED_BACKEND=${ICED_BACKEND:-tiny-skia} \
      setsid "$bin" "$@" </dev/null >"$state/app.log" 2>&1 &
    echo $! > "$state/app.pid"
    window=
    for _ in $(seq 300); do
      alive app || die "the app exited: $(tail -n 20 "$state/app.log")"
      window=$(DISPLAY=$d xdotool search --onlyvisible --pid "$(cat "$state/app.pid")" 2>/dev/null | head -n 1) || true
      [ -n "$window" ] && break
      sleep 0.1
    done
    [ -n "$window" ] || die "no window after 30 s: $(tail -n 20 "$state/app.log")"
    # No window manager gives the window the focus: give it the keyboard.
    DISPLAY=$d xdotool windowfocus --sync "$window" 2>/dev/null || true
    echo "display $d, pid $(cat "$state/app.pid"), window $window"
    DISPLAY=$d xdotool getwindowgeometry "$window" | sed 1d
    ;;
  click)
    x=${2:?usage: tools/gui.sh click X Y [BUTTON]} y=${3:?usage: tools/gui.sh click X Y [BUTTON]}
    need xdotool
    DISPLAY=$(display) xdotool mousemove --sync "$x" "$y"
    focus_pointer
    DISPLAY=$(display) xdotool click "${4:-1}"
    ;;
  focus)
    need xdotool
    focus_pointer
    ;;
  xdo)
    shift
    need xdotool
    DISPLAY=$(display) xdotool "$@"
    ;;
  shot)
    out=${2:?usage: tools/gui.sh shot FILE.png}
    need import
    DISPLAY=$(display) import -window root "$out"
    echo "$out"
    ;;
  log)
    cat "$state/app.log" 2>/dev/null || true
    ;;
  stop)
    stop_pid app
    if [ -f "$state/xvfb.pid" ]; then
      stop_pid xvfb
      rm -f "$state/display" "$state/displayfd"
    fi
    echo "stopped"
    ;;
  *)
    sed -n '2,/^set -euo/p' "$0" | sed '$d; s/^# \{0,1\}//' >&2
    exit 2
    ;;
esac
