"""Check that the reviewed inputs and corresponding MPL sources match the release."""
import hashlib
from pathlib import Path
import re
import sys
import tomllib

ROOT = Path(__file__).resolve().parent.parent
STAMP = ROOT / 'licenses/dependencies.sha256'
REPORT = ROOT / 'licenses/third-party.html'


def check_mpl_sources():
    packages = tomllib.loads((ROOT / 'Cargo.lock').read_text(encoding='utf-8'))['package']
    checksums = {f"{p['name']}-{p['version']}.crate": p['checksum'] for p in packages if 'checksum' in p}
    groups = re.findall(r'<h2>Mozilla Public License 2\.0</h2><p>([^<]+)</p>',
                        REPORT.read_text(encoding='utf-8'))
    expected = {f"{name}-{version}.crate" for group in groups for name, version in
                (label.rsplit(' ', 1) for label in group.split(', '))}
    archives = {path.name: path for path in (ROOT / 'licenses/mpl-source').glob('*.crate')}
    if expected != archives.keys():
        sys.exit('MPL source archives do not match the reviewed Windows license report')
    for name, path in archives.items():
        if hashlib.sha256(path.read_bytes()).hexdigest() != checksums.get(name):
            sys.exit(f'MPL source archive {name} does not match Cargo.lock')


def fingerprint():
    digest = hashlib.sha256()
    reviewed = [ROOT / name for name in (
        'Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', '.cargo/config.toml', 'about.toml',
        'about.hbs', 'LICENSE', 'licenses/third-party.html', 'licenses/source-index.html',
    )]
    reviewed += sorted((ROOT / 'licenses/embedded').iterdir())
    for path in reviewed:
        name = path.relative_to(ROOT).as_posix()
        data = path.read_text(encoding='utf-8')
        # The release workflow changes the application version without changing
        # dependencies. Keep all dependency versions in the fingerprint.
        if name == 'Cargo.toml':
            data = re.sub(r'(?m)^(version = ")[^"]+("\s*)$', r'\g<1>APP_VERSION\2', data, count=1)
        elif name == 'Cargo.lock':
            data = re.sub(r'(?m)(\[\[package\]\]\nname = "mind-pkm"\nversion = ")[^"]+',
                          r'\g<1>APP_VERSION', data, count=1)
        digest.update(name.encode() + b'\0' + data.encode())
    return digest.hexdigest()


if __name__ == '__main__':
    check_mpl_sources()
    value = fingerprint()
    if sys.argv[1:] == ['--update']:
        STAMP.write_text(value + '\n', encoding='utf-8')
    elif sys.argv[1:] or not STAMP.exists() or STAMP.read_text(encoding='utf-8').strip() != value:
        sys.exit('Changes to dependencies or license materials require review; see licenses/README.md')
