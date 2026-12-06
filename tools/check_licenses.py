"""Detect dependency/feature changes requiring a fresh license review."""
import hashlib
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent.parent
STAMP = ROOT / 'licenses/dependencies.sha256'


def fingerprint():
    digest = hashlib.sha256()
    for name in ('Cargo.toml', 'Cargo.lock'):
        data = (ROOT / name).read_text(encoding='utf-8')
        # The release workflow changes the application version without changing
        # dependencies. Keep all dependency versions in the fingerprint.
        if name == 'Cargo.toml':
            data = re.sub(r'(?m)^(version = ")[^"]+("\s*)$', r'\g<1>APP_VERSION\2', data, count=1)
        else:
            data = re.sub(r'(?m)(\[\[package\]\]\nname = "mind-pkm"\nversion = ")[^"]+',
                          r'\g<1>APP_VERSION', data, count=1)
        digest.update(name.encode() + b'\0' + data.encode())
    return digest.hexdigest()


if __name__ == '__main__':
    value = fingerprint()
    if sys.argv[1:] == ['--update']:
        STAMP.write_text(value + '\n', encoding='utf-8')
    elif sys.argv[1:] or not STAMP.exists() or STAMP.read_text(encoding='utf-8').strip() != value:
        sys.exit('Dependency or feature changes require a license review; see licenses/README.md')
