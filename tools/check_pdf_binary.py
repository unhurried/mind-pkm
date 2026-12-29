"""Catch reintroduction of the old PDF glyph-name tables in release builds."""
from pathlib import Path
import sys


def check(path):
    data = path.read_bytes()
    # Distinctive entries from the old pdf-extract and upstream lopdf tables.
    # The license review also pins the source of the bundled PDF reader.
    for marker in (b'angleleftBigg', b'anglerightBigg', b'bracerightmid2', b'Germandbls2'):
        if marker in data:
            sys.exit(f'{path}: found an old PDF glyph table marker ({marker.decode()})')


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit('Usage: check_pdf_binary.py EXECUTABLE')
    check(Path(sys.argv[1]))
