"""Prepare, publish, and recover signed releases."""
from datetime import datetime, timezone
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

SOURCE = Path('source')
ASSETS = {
    'mind-pkm.exe': SOURCE / 'target/release/mind-pkm.exe',
    'codesign.cer': SOURCE / 'assets/codesign.cer',
}
LEGACY_PACKAGE = 'mind-pkm-windows-x64.zip'
SOURCE_PACKAGE = 'third-party-sources.zip'
EMBEDDED_INDEX = 'licenses/source-index.html'


def release_assets(tagged=None, commit=None):
    # Existing tags keep their original asset set, including when prepare is
    # processing a newer checkout. Recovery may check out an older commit.
    def has_file(path):
        if tagged and tagged != commit:
            return bool(run('git', 'ls-tree', tagged, '--', path, cwd=SOURCE))
        return (SOURCE / path).is_file()

    if has_file(EMBEDDED_INDEX):
        return {**ASSETS, SOURCE_PACKAGE: SOURCE / 'target/release' / SOURCE_PACKAGE}
    if has_file('licenses/third-party.html'):
        return {LEGACY_PACKAGE: SOURCE / 'target/release' / LEGACY_PACKAGE,
                'codesign.cer': ASSETS['codesign.cer']}
    return ASSETS


def package_release():
    assets = release_assets()
    package = next((name for name in (SOURCE_PACKAGE, LEGACY_PACKAGE) if name in assets), None)
    if package is None:
        return  # Historical releases were distributed as a standalone exe.
    notices = SOURCE / 'licenses'
    run(sys.executable, 'tools/check_licenses.py', cwd=SOURCE)
    with zipfile.ZipFile(assets[package], 'w', zipfile.ZIP_DEFLATED) as archive:
        if package == LEGACY_PACKAGE:
            archive.write(SOURCE / 'target/release/mind-pkm.exe', 'mind-pkm.exe')
        archive.write(SOURCE / 'LICENSE', 'LICENSE')
        for path in sorted(notices.rglob('*')):
            if path.is_file() and path != SOURCE / EMBEDDED_INDEX:
                archive.write(path, path.relative_to(SOURCE))


VERSION = re.compile(r'(?m)^(\[package\]\nname = "mind-pkm"\nversion = )"([0-9]+\.[0-9]+\.[0-9]+)"$')
LOCK_VERSION = re.compile(r'(?m)^(\[\[package\]\]\nname = "mind-pkm"\nversion = )"([0-9]+\.[0-9]+\.[0-9]+)"$')
CONVENTIONAL = re.compile(r'^([a-z][a-z0-9-]*)(?:\([^\n)]+\))?(!)?: \S')
BREAKING = re.compile(r'(?m)^(?:BREAKING CHANGE|BREAKING-CHANGE): \S')


def run(*args, cwd=None):
    return subprocess.run(args, cwd=cwd, check=True, encoding='utf-8',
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
    repo = os.environ['GITHUB_REPOSITORY']
    # Check repository access first so a repository-level 404 is not treated as
    # a missing release. Other HTTP and network errors propagate as failures.
    if api(f'/repos/{repo}') is None:
        raise RuntimeError('Cannot access repository')
    release = api(f'/repos/{repo}/releases/tags/{urllib.parse.quote(tag, safe="")}')
    if release is None:
        return None, set()
    assets = set()
    page = 1
    while True:
        batch = api(f'/repos/{repo}/releases/{release["id"]}/assets?per_page=100&page={page}')
        if batch is None:
            raise RuntimeError('Cannot access release assets')
        assets.update(asset['name'] for asset in batch if asset['state'] == 'uploaded')
        if len(batch) < 100:
            break
        page += 1
    return release, assets


def tag_commit(tag):
    # ls-remote without --exit-code returns success for an absent ref, but
    # nonzero for a failed lookup. Annotated tags have a peeled ^{} entry.
    refs = run('git', 'ls-remote', '--tags', 'origin',
               f'refs/tags/{tag}', f'refs/tags/{tag}^{{}}', cwd=SOURCE)
    entries = dict(line.split('\t', 1)[::-1] for line in refs.splitlines())
    ref = f'refs/tags/{tag}'
    return entries.get(ref + '^{}', entries.get(ref))


def state(*, resume=False):
    manifest = (SOURCE / 'Cargo.toml').read_text(encoding='utf-8')
    match = VERSION.search(manifest)
    if not match:
        raise RuntimeError('No package version in Cargo.toml')
    tag = 'v' + match.group(2)
    commit = run('git', 'rev-parse', 'HEAD', cwd=SOURCE)
    tagged = tag_commit(tag)
    release, assets = release_info(tag)
    recovery = os.environ.get('RECOVERY') == 'true'
    complete = release is not None and not release['draft'] and set(release_assets(tagged, commit)) <= assets
    if tagged is None and release is not None:
        raise RuntimeError(f'{tag} has a release but no tag')
    if tagged and tagged != commit and (recovery or (not complete and not resume)):
        raise RuntimeError(f'{tag} points to {tagged}, not {commit}; refusing to modify it')
    return tag, commit, tagged, release, assets, not complete


def release_changes(previous):
    entries = run('git', 'log', '-z', '--encoding=UTF-8', '--format=%h%x00%B',
                  f'{previous}..HEAD', cwd=SOURCE).split('\0')
    groups = {3: [], 2: [], 1: []}
    for sha, message in zip(entries[::2], entries[1::2]):
        subject = message.split('\n', 1)[0]
        match = CONVENTIONAL.match(subject)
        if not match:
            continue
        if match.group(2) or BREAKING.search(message):
            groups[3].append((sha, subject))
        elif match.group(1) == 'feat':
            groups[2].append((sha, subject))
        elif match.group(1) == 'fix':
            groups[1].append((sha, subject))
    return groups


def prepare_release_commit(tag, groups):
    major, minor, patch = map(int, tag[1:].split('.'))
    if groups[3]:
        version = f'{major + 1}.0.0'
    elif groups[2]:
        version = f'{major}.{minor + 1}.0'
    else:
        version = f'{major}.{minor}.{patch + 1}'

    files = {}
    for name, pattern in [('Cargo.toml', VERSION), ('Cargo.lock', LOCK_VERSION)]:
        path = SOURCE / name
        current = path.read_text(encoding='utf-8')
        matches = list(pattern.finditer(current))
        if len(matches) != 1 or matches[0].group(2) != tag[1:]:
            raise RuntimeError(f'{name} does not contain the current Mind PKM version {tag[1:]}')
        files[path] = pattern.sub(lambda match: f'{match.group(1)}"{version}"', current)

    repo_url = os.environ['GITHUB_SERVER_URL'] + '/' + os.environ['GITHUB_REPOSITORY']
    date = datetime.now(timezone.utc).date().isoformat()
    lines = [f'## [{version}]({repo_url}/compare/{tag}...v{version}) ({date})']
    for level, heading in [(3, 'Breaking Changes'), (2, 'Features'), (1, 'Bug Fixes')]:
        if groups[level]:
            lines.extend(['', f'### {heading}', ''])
            lines.extend(f'* {subject} ([{sha}]({repo_url}/commit/{sha}))'
                         for sha, subject in groups[level])
    changelog = SOURCE / 'CHANGELOG.md'
    header, body = changelog.read_text(encoding='utf-8').split('\n', 1)
    files[changelog] = f'{header}\n\n' + '\n'.join(lines) + '\n\n' + body.lstrip('\n')

    for path, contents in files.items():
        path.write_text(contents, encoding='utf-8', newline='\n')
    run('git', 'add', '--', *(path.name for path in files), cwd=SOURCE)
    run('git', '-c', 'user.name=github-actions[bot]',
        '-c', 'user.email=41898282+github-actions[bot]@users.noreply.github.com',
        'commit', '-m', f'chore(release): {version}', cwd=SOURCE)
    print(f'Prepared v{version}')


def prepare():
    recovery = os.environ.get('RECOVERY') == 'true'
    tag, commit, tagged, _, _, needed = state(resume=not recovery)
    new_commit = False
    catch_up = False
    if not recovery:
        if tagged is None:
            raise RuntimeError(f'{tag} is missing its baseline tag; recover the release first')
        if tagged != commit:
            run('git', 'merge-base', '--is-ancestor', tagged, commit, cwd=SOURCE)
        if needed and tagged != commit:
            run('git', 'checkout', '--detach', tagged, cwd=SOURCE)
            catch_up = True
        if not needed:
            groups = release_changes(tagged)
            needed = new_commit = any(groups.values())
            if new_commit:
                prepare_release_commit(tag, groups)
            else:
                print(f'No changes requiring a release since {tag}')
    with open(os.environ['GITHUB_OUTPUT'], 'a', encoding='utf-8') as output:
        for key, value in [('needed', needed), ('new_commit', new_commit), ('catch_up', catch_up)]:
            output.write(f'{key}={str(value).lower()}\n')


def publish_release(tag, commit, tagged, release, assets):
    expected_assets = release_assets(tagged, commit)
    if tagged is None:
        # Creating the ref explicitly fails on a race instead of moving a tag.
        run('gh', 'api', '--method', 'POST', 'repos/{owner}/{repo}/git/refs',
            '-f', f'ref=refs/tags/{tag}', '-f', f'sha={commit}')
    if release is None:
        args = ['gh', 'release', 'create', tag, '--verify-tag', '--draft', '--generate-notes']
        if SOURCE_PACKAGE in expected_assets:
            url = os.environ['GITHUB_SERVER_URL'] + '/' + os.environ['GITHUB_REPOSITORY']
            args += ['--notes', 'Download **mind-pkm.exe** to run Mind PKM. '
                     'See **Help → Licenses...** or download the '
                     f'[third-party notices and corresponding source]({url}/releases/download/{tag}/{SOURCE_PACKAGE}).']
        run(*args)
    missing = [str(path) for name, path in expected_assets.items() if name not in assets]
    if missing:
        # Do not use --clobber: retries must never replace an existing asset.
        run('gh', 'release', 'upload', tag, *missing)
    if release is None or release['draft']:
        args = ['gh', 'release', 'edit', tag, '--draft=false']
        if os.environ.get('RECOVERY') == 'true':
            args.append('--latest=false')
        run(*args)


def main():
    if sys.argv[1] == 'package':
        package_release()
        return
    if sys.argv[1] == 'prepare':
        prepare()
        return
    tag, commit, tagged, release, assets, needed = state()
    print(f'{tag} at {commit}: ' + ('release needed' if needed else 'already complete'))
    if sys.argv[1] == 'check':
        with open(os.environ['GITHUB_OUTPUT'], 'a', encoding='utf-8') as output:
            output.write(f'needed={str(needed).lower()}\n')
        return
    if sys.argv[1] != 'publish':
        raise ValueError('Expected prepare, check, or publish')
    os.environ['GH_REPO'] = os.environ['GITHUB_REPOSITORY']
    push_release_commit = '--push-release-commit' in sys.argv[2:]
    if push_release_commit and tagged is not None:
        raise RuntimeError(f'{tag} already exists')
    if not needed:
        return
    if push_release_commit:
        # If main moved during the build, push neither ref. Its queued run can
        # prepare a release from the newer source.
        run('git', 'push', '--atomic', 'origin', 'HEAD:refs/heads/main',
            f'HEAD:refs/tags/{tag}', cwd=SOURCE)
        tagged = commit
    publish_release(tag, commit, tagged, release, assets)


if __name__ == '__main__':
    main()
