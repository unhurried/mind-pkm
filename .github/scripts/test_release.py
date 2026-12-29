import importlib.util
import os
from pathlib import Path
import tempfile
import unittest
import zipfile
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('release', Path(__file__).with_name('release.py'))
release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(release)

HEAD, OTHER = 'a' * 40, 'b' * 40
DRAFT, PUBLISHED = {'draft': True}, {'draft': False}
ALL = set(release.ASSETS)


class ReleaseTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.source = Path(temp.name)
        self.output = self.source / 'output'
        self.commands = []
        for p in (patch.object(release, 'SOURCE', self.source),
                  patch.object(release, 'run', side_effect=self.run_command),
                  patch.dict(os.environ, {'GITHUB_REPOSITORY': 'owner/repo', 'GITHUB_REF_NAME': 'main',
                                          'GITHUB_SERVER_URL': 'https://github.com',
                                          'GITHUB_OUTPUT': str(self.output)})):
            p.start()
            self.addCleanup(p.stop)
        self.version('1.2.3')

    def run_command(self, *args):
        if args[:2] == ('git', 'rev-parse'):
            return HEAD
        self.commands.append(args)
        return ''

    def version(self, version, branch='main'):
        os.environ['GITHUB_REF_NAME'] = branch
        (self.source / 'Cargo.toml').write_text(f'[package]\nname = "mind-pkm"\nversion = "{version}"\n')
        (self.source / 'CHANGELOG.md').write_text(
            f'# Changelog\n\n## {version} (2027-01-01)\n\n### Features\n\n* feat: new\n\n## 1.2.2 (2026-12-31)\n\n* fix: old\n')

    def on_github(self, tagged, info):
        for p in (patch.object(release, 'tag_commit', return_value=tagged),
                  patch.object(release, 'release_info', return_value=info)):
            p.start()
            self.addCleanup(p.stop)

    def needed(self, tagged, info):
        self.on_github(tagged, info)
        release.check()
        return self.output.read_text()

    def test_new_version_is_released(self):
        self.assertEqual(self.needed(None, (None, set())), 'needed=true\n')

    def test_complete_release_is_left_alone(self):
        self.assertEqual(self.needed(OTHER, (PUBLISHED, ALL)), 'needed=false\n')
        release.publish()
        self.assertEqual(self.commands, [])

    def test_incomplete_release_of_another_commit_is_refused(self):
        self.on_github(OTHER, (PUBLISHED, {'mind-pkm.exe'}))
        with self.assertRaisesRegex(RuntimeError, 'refusing to modify'):
            release.state()

    def test_release_without_tag_fails(self):
        self.on_github(None, (PUBLISHED, set()))
        with self.assertRaisesRegex(RuntimeError, 'no tag'):
            release.state()

    def test_failed_tag_lookup_is_not_a_missing_tag(self):
        with patch.object(release, 'tag_commit', side_effect=RuntimeError('lookup failed')):
            with self.assertRaisesRegex(RuntimeError, 'lookup failed'):
                release.state()

    def test_version_has_to_match_the_branch(self):
        for version, branch in (('1.2.3-beta.1', 'main'), ('1.2.3', 'beta')):
            self.version(version, branch)
            with self.assertRaisesRegex(RuntimeError, 'does not belong'):
                release.state()

    def test_stable_version_is_published_as_latest_with_its_changes(self):
        self.on_github(None, (None, set()))
        release.publish()
        tag, create, upload, edit = self.commands
        self.assertIn(f'sha={HEAD}', tag)
        text = create[-1]
        self.assertIn('* feat: new', text)
        self.assertIn('/owner/repo/releases/download/v1.2.3/third-party-sources.zip', text)
        self.assertNotIn('fix: old', text)
        self.assertEqual(upload[3:], ('v1.2.3', *map(str, release.ASSETS.values())))
        self.assertEqual(edit[3:], ('v1.2.3', '--draft=false', '--latest'))

    def test_beta_is_published_as_a_prerelease(self):
        self.version('1.3.0-beta.2', 'beta')
        self.on_github(None, (None, set()))
        release.publish()
        self.assertEqual(self.commands[-1][3:], ('v1.3.0-beta.2', '--draft=false', '--prerelease'))
        self.assertFalse(any('--latest' in command for command in self.commands))

    def test_interrupted_release_gets_only_the_missing_assets(self):
        self.on_github(HEAD, (DRAFT, ALL - {'codesign.cer'}))
        release.publish()
        self.assertEqual(self.commands, [
            ('gh', 'release', 'upload', 'v1.2.3', str(release.ASSETS['codesign.cer'])),
            ('gh', 'release', 'edit', 'v1.2.3', '--draft=false', '--latest')])

    def test_changelog_of_another_version_stops_before_the_tag(self):
        (self.source / 'CHANGELOG.md').write_text('# Changelog\n\n## 1.2.2 (2026-12-31)\n\n* fix: old\n')
        self.on_github(None, (None, set()))
        with self.assertRaisesRegex(RuntimeError, 'newest section'):
            release.publish()
        self.assertEqual(self.commands, [])

    def test_a_draft_is_found_among_the_releases(self):
        draft = {'tag_name': 'v1.2.3', 'draft': True,
                 'assets': [{'name': 'mind-pkm.exe', 'state': 'uploaded'}, {'name': 'codesign.cer', 'state': 'starter'}]}
        with patch.object(release, 'api', return_value=[{'tag_name': 'v1.2.2'}, draft]):
            self.assertEqual(release.release_info('v1.2.3'), (draft, {'mind-pkm.exe'}))
            self.assertEqual(release.release_info('v9.9.9'), (None, set()))

    def test_package_holds_the_notices_without_the_embedded_index(self):
        (self.source / 'target/release').mkdir(parents=True)
        (self.source / 'licenses/mpl-source').mkdir(parents=True)
        (self.source / release.EMBEDDED_INDEX).write_text('embedded index')
        (self.source / 'LICENSE').write_text('Mind PKM license')
        (self.source / 'licenses/mpl-source/library.crate').write_bytes(b'source')
        release.package()
        with zipfile.ZipFile(self.source / release.ASSETS[release.SOURCE_PACKAGE]) as archive:
            self.assertEqual(set(archive.namelist()), {'LICENSE', 'licenses/mpl-source/library.crate'})


if __name__ == '__main__':
    unittest.main()
