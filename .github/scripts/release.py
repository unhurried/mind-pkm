"""Inspect and recover a GitHub release without overwriting existing assets."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request

SOURCE = Path('source')
ASSETS = {
    'mind-pkm.exe': SOURCE / 'target/release/mind-pkm.exe',
    'codesign.cer': SOURCE / 'assets/codesign.cer',
}
PENDING_LABEL = 'autorelease: pending'
TAGGED_LABEL = 'autorelease: tagged'


def run(*args, cwd=None):
    return subprocess.run(args, cwd=cwd, check=True, text=True, stdout=subprocess.PIPE).stdout.strip()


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


def state():
    manifest = (SOURCE / 'Cargo.toml').read_text(encoding='utf-8')
    match = re.search(r'^version = "([0-9A-Za-z.+-]+)"$', manifest, re.MULTILINE)
    if not match:
        raise RuntimeError('No package version in Cargo.toml')
    tag = 'v' + match.group(1)
    commit = run('git', 'rev-parse', 'HEAD', cwd=SOURCE)
    tagged = tag_commit(tag)
    release, assets = release_info(tag)
    recovery = os.environ.get('RECOVERY') == 'true'
    complete = release is not None and not release['draft'] and set(ASSETS) <= assets
    if tagged is None and release is not None:
        raise RuntimeError(f'{tag} has a release but no tag')
    if tagged and tagged != commit and (recovery or not complete):
        raise RuntimeError(f'{tag} points to {tagged}, not {commit}; refusing to modify it')
    return tag, commit, tagged, release, assets, not complete


def publish_release(tag, commit, tagged, release, assets):
    if tagged is None:
        # Creating the ref explicitly fails on a race instead of moving a tag.
        run('gh', 'api', '--method', 'POST', 'repos/{owner}/{repo}/git/refs',
            '-f', f'ref=refs/tags/{tag}', '-f', f'sha={commit}')
    if release is None:
        run('gh', 'release', 'create', tag, '--verify-tag', '--draft', '--generate-notes')
    missing = [str(path) for name, path in ASSETS.items() if name not in assets]
    if missing:
        # Do not use --clobber: retries must never replace an existing asset.
        run('gh', 'release', 'upload', tag, *missing)
    if release is None or release['draft']:
        args = ['gh', 'release', 'edit', tag, '--draft=false']
        if os.environ.get('RECOVERY') == 'true':
            args.append('--latest=false')
        run(*args)


def mark_release_pr_tagged(tag, tagged):
    repo = os.environ['GITHUB_REPOSITORY']
    related = api(f'/repos/{repo}/commits/{tagged}/pulls?per_page=100')
    if related is None:
        raise RuntimeError(f'Cannot list pull requests for {tag} at {tagged}')
    for pr in related:
        if (not pr['merged_at'] or pr['merge_commit_sha'] != tagged
                or pr['base']['ref'] != 'main'
                or pr['title'] != f'chore(main): release {tag[1:]}'):
            continue
        labels = {label['name'] for label in pr['labels']}
        if PENDING_LABEL not in labels:
            continue
        if TAGGED_LABEL not in labels:
            tagged_label_path = urllib.parse.quote(TAGGED_LABEL, safe='')
            if api(f'/repos/{repo}/labels/{tagged_label_path}') is None:
                run('gh', 'api', '--method', 'POST', f'repos/{repo}/labels',
                    '-f', f'name={TAGGED_LABEL}', '-f', 'color=ededed')
            added = json.loads(run('gh', 'api', '--method', 'POST',
                                   f'repos/{repo}/issues/{pr["number"]}/labels',
                                   '-f', f'labels[]={TAGGED_LABEL}'))
            if TAGGED_LABEL not in {label['name'] for label in added}:
                raise RuntimeError(f'Could not add {TAGGED_LABEL} to PR #{pr["number"]}')
        # Add first, so a failed update leaves the PR discoverable on retry.
        pending_label_path = urllib.parse.quote(PENDING_LABEL, safe='')
        run('gh', 'api', '--method', 'DELETE',
            f'repos/{repo}/issues/{pr["number"]}/labels/{pending_label_path}')
        print(f'Marked release PR #{pr["number"]} as tagged for {tag}')


def main():
    tag, commit, tagged, release, assets, needed = state()
    print(f'{tag} at {commit}: ' + ('release needed' if needed else 'already complete'))
    if sys.argv[1] == 'check':
        with open(os.environ['GITHUB_OUTPUT'], 'a', encoding='utf-8') as output:
            output.write(f'needed={str(needed).lower()}\n')
        return
    if sys.argv[1] != 'publish':
        raise ValueError('Expected check or publish')
    os.environ['GH_REPO'] = os.environ['GITHUB_REPOSITORY']
    if needed:
        publish_release(tag, commit, tagged, release, assets)
    mark_release_pr_tagged(tag, tagged or commit)


if __name__ == '__main__':
    main()
