"""Package and publish the signed release of the commit that is checked out.

The commit already carries its version and changelog. Running the workflow
again completes a release that was interrupted.

    release.py check     writes needed=true|false to GITHUB_OUTPUT
    release.py package   writes the third-party sources archive
    release.py publish   tags the commit and publishes its release
"""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request
import zipfile

SOURCE = Path('.')
OUTPUT = Path('target/release')
SOURCE_PACKAGE = 'third-party-sources.zip'
EMBEDDED_INDEX = 'licenses/source-index.html'
ASSETS = {
    'mind-pkm.exe': OUTPUT / 'mind-pkm.exe',
    'codesign.cer': Path('assets/codesign.cer'),
    SOURCE_PACKAGE: OUTPUT / SOURCE_PACKAGE,
}
VERSION = re.compile(r'(?m)^\[package\]\nname = "mind-pkm"\nversion = "([0-9]+\.[0-9]+\.[0-9]+(?:-beta\.[0-9]+)?)"$')


def run(*args):
    return subprocess.run(args, cwd=SOURCE, check=True, encoding='utf-8',
                          stdout=subprocess.PIPE).stdout.strip()


def api(path):
    request = urllib.request.Request(
        os.environ.get('GITHUB_API_URL', 'https://api.github.com') + path,
        headers={'Authorization': 'Bearer ' + os.environ['GH_TOKEN'],
                 'Accept': 'application/vnd.github+json', 'User-Agent': 'mind-pkm-release'},
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return None
        raise


def release_info(tag):
    """The release of a tag, also while it is a draft, and its uploaded assets."""
    repo = os.environ['GITHUB_REPOSITORY']
    # Looking a release up by its tag does not find drafts: go through the list.
    page = 1
    while True:
        batch = api(f'/repos/{repo}/releases?per_page=100&page={page}')
        if batch is None:
            raise RuntimeError('Cannot access the releases')
        for release in batch:
            if release['tag_name'] == tag:
                return release, {asset['name'] for asset in release['assets'] if asset['state'] == 'uploaded'}
        if len(batch) < 100:
            return None, set()
        page += 1


def tag_commit(tag):
    # ls-remote without --exit-code returns success for an absent ref, but
    # nonzero for a failed lookup. Annotated tags have a peeled ^{} entry.
    ref = f'refs/tags/{tag}'
    refs = run('git', 'ls-remote', '--tags', 'origin', ref, ref + '^{}')
    entries = dict(line.split('\t', 1)[::-1] for line in refs.splitlines())
    return entries.get(ref + '^{}', entries.get(ref))


def is_prerelease(tag):
    return '-' in tag


def state():
    match = VERSION.search((SOURCE / 'Cargo.toml').read_text(encoding='utf-8'))
    if not match:
        raise RuntimeError('No package version in Cargo.toml')
    tag = 'v' + match.group(1)
    branch = os.environ['GITHUB_REF_NAME']
    if is_prerelease(tag) != (branch == 'beta'):
        raise RuntimeError(f'{tag} does not belong on the branch {branch}')
    commit = run('git', 'rev-parse', 'HEAD')
    tagged = tag_commit(tag)
    release, assets = release_info(tag)
    complete = release is not None and not release['draft'] and set(ASSETS) <= assets
    if tagged is None and release is not None:
        raise RuntimeError(f'{tag} has a release but no tag')
    if tagged and tagged != commit and not complete:
        raise RuntimeError(f'{tag} points to {tagged}, not {commit}; refusing to modify it')
    return tag, commit, tagged, release, assets, not complete


def check():
    tag, commit, *_, needed = state()
    print(f'{tag} at {commit}: ' + ('release needed' if needed else 'already complete'))
    with open(os.environ['GITHUB_OUTPUT'], 'a', encoding='utf-8') as output:
        output.write(f'needed={str(needed).lower()}\n')


def package():
    run(sys.executable, 'tools/check_licenses.py')
    with zipfile.ZipFile(SOURCE / ASSETS[SOURCE_PACKAGE], 'w', zipfile.ZIP_DEFLATED) as archive:
        archive.write(SOURCE / 'LICENSE', 'LICENSE')
        for path in sorted((SOURCE / 'licenses').rglob('*')):
            if path.is_file() and path != SOURCE / EMBEDDED_INDEX:
                archive.write(path, path.relative_to(SOURCE))


def notes(tag):
    """The text of a release: how to get the application, then what changed."""
    url = f"{os.environ['GITHUB_SERVER_URL']}/{os.environ['GITHUB_REPOSITORY']}"
    sections = (SOURCE / 'CHANGELOG.md').read_text(encoding='utf-8').split('\n## ')
    if len(sections) < 2 or sections[1].split(' ', 1)[0] != tag[1:]:
        raise RuntimeError(f'The newest section of CHANGELOG.md is not {tag[1:]}')
    changes = sections[1].split('\n', 1)[1].strip()
    return ('Download **mind-pkm.exe** to run Mind PKM. '
            'See **Help → Licenses...** or download the '
            f'[third-party notices and corresponding source]({url}/releases/download/{tag}/{SOURCE_PACKAGE}).'
            f'\n\n{changes}\n')


def publish():
    tag, commit, tagged, release, assets, needed = state()
    if not needed:
        return
    os.environ['GH_REPO'] = os.environ['GITHUB_REPOSITORY']
    if release is None:
        text = notes(tag)
    if tagged is None:
        # Creating the ref explicitly fails on a race instead of moving a tag.
        run('gh', 'api', '--method', 'POST', 'repos/{owner}/{repo}/git/refs',
            '-f', f'ref=refs/tags/{tag}', '-f', f'sha={commit}')
    kind = '--prerelease' if is_prerelease(tag) else '--latest'
    if release is None:
        run('gh', 'release', 'create', tag, '--verify-tag', '--draft', '--title', tag, '--notes', text)
    missing = [str(path) for name, path in ASSETS.items() if name not in assets]
    if missing:
        # Do not use --clobber: retries must never replace an existing asset.
        run('gh', 'release', 'upload', tag, *missing)
    if release is None or release['draft']:
        run('gh', 'release', 'edit', tag, '--draft=false', kind)


if __name__ == '__main__':
    commands = {'check': check, 'package': package, 'publish': publish}
    if len(sys.argv) != 2 or sys.argv[1] not in commands:
        sys.exit('usage: release.py check|package|publish')
    commands[sys.argv[1]]()
