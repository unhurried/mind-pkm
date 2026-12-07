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


class ReleaseStateTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.source = Path(self.temp.name)
        (self.source / 'Cargo.toml').write_text('[package]\nname = "mind-pkm"\nversion = "1.2.3"\n')
        self.patches = [patch.object(release, 'SOURCE', self.source),
                        patch.object(release, 'run', side_effect=lambda *args, **kwargs:
                                     '' if 'ls-tree' in args else 'a' * 40),
                        patch.dict(os.environ, {'RECOVERY': 'false'})]
        for p in self.patches:
            p.start()
            self.addCleanup(p.stop)

    def check_state(self, tag, info):
        with patch.object(release, 'tag_commit', return_value=tag), \
             patch.object(release, 'release_info', return_value=info):
            return release.state()

    def test_new_release(self):
        self.assertTrue(self.check_state(None, (None, set()))[-1])

    def test_complete_release_skipped_on_later_push(self):
        info = ({'draft': False}, set(release.ASSETS))
        self.assertFalse(self.check_state('b' * 40, info)[-1])

    def test_incomplete_release_requires_original_commit(self):
        with self.assertRaisesRegex(RuntimeError, 'refusing to modify'):
            self.check_state('b' * 40, ({'draft': False}, {'mind-pkm.exe'}))
        self.assertTrue(self.check_state('a' * 40, ({'draft': True}, set()))[-1])

    def test_recovery_rejects_different_commit_even_if_complete(self):
        with patch.dict(os.environ, {'RECOVERY': 'true'}):
            with self.assertRaisesRegex(RuntimeError, 'refusing to modify'):
                self.check_state('b' * 40, ({'draft': False}, set(release.ASSETS)))

    def test_release_without_tag_fails(self):
        with self.assertRaisesRegex(RuntimeError, 'no tag'):
            self.check_state(None, ({'draft': False}, set()))

    def test_tag_lookup_failure_is_not_treated_as_missing(self):
        with patch.object(release, 'tag_commit', side_effect=RuntimeError('lookup failed')):
            with self.assertRaisesRegex(RuntimeError, 'lookup failed'):
                release.state()

    def test_recovery_uploads_only_missing_asset_and_does_not_set_latest(self):
        state = ('v1.2.3', 'a' * 40, 'a' * 40,
                 {'draft': True}, {'mind-pkm.exe'}, True)
        with patch.object(release, 'state', return_value=state), \
             patch.object(release, 'run') as command, \
             patch.object(release.sys, 'argv', ['release.py', 'publish']), \
             patch.dict(os.environ, {'RECOVERY': 'true', 'GITHUB_REPOSITORY': 'owner/repo'}):
            release.main()
        command.assert_any_call('gh', 'release', 'upload', 'v1.2.3',
                                str(release.ASSETS['codesign.cer']))
        command.assert_any_call('gh', 'release', 'edit', 'v1.2.3',
                                '--draft=false', '--latest=false')
        self.assertEqual(command.call_count, 2)

    def test_package_contains_executable_and_notices(self):
        (self.source / 'target/release').mkdir(parents=True)
        (self.source / 'licenses/embedded').mkdir(parents=True)
        (self.source / 'target/release/mind-pkm.exe').write_bytes(b'executable')
        (self.source / 'LICENSE').write_text('Mind PKM license')
        (self.source / 'licenses/third-party.html').write_text('third party')
        (self.source / 'licenses/embedded/data.txt').write_text('embedded notice')
        release.package_release()
        with zipfile.ZipFile(self.source / 'target/release' / release.LEGACY_PACKAGE) as archive:
            self.assertEqual(set(archive.namelist()), {
                'mind-pkm.exe', 'LICENSE', 'licenses/third-party.html', 'licenses/embedded/data.txt'})
            self.assertEqual(archive.read('licenses/embedded/data.txt'), b'embedded notice')

    def test_legacy_zip_release_and_previous_exe_only_tag(self):
        (self.source / 'licenses').mkdir()
        (self.source / 'licenses/third-party.html').write_text('notices')
        self.assertEqual(set(release.release_assets()), {release.LEGACY_PACKAGE, 'codesign.cer'})
        self.assertEqual(set(release.release_assets('old', 'new')), set(release.ASSETS))

    def test_standalone_release_has_separate_corresponding_source(self):
        (self.source / 'target/release').mkdir(parents=True)
        (self.source / 'licenses/mpl-source').mkdir(parents=True)
        (self.source / release.EMBEDDED_INDEX).write_text('embedded index')
        (self.source / 'LICENSE').write_text('Mind PKM license')
        (self.source / 'licenses/mpl-source/library.crate').write_bytes(b'source')
        published = {'mind-pkm.exe', 'codesign.cer', release.SOURCE_PACKAGE}
        self.assertEqual(set(release.release_assets()), published)
        self.assertTrue(self.check_state('a' * 40, ({'draft': False}, published - {release.SOURCE_PACKAGE}))[-1])
        self.assertFalse(self.check_state('a' * 40, ({'draft': False}, published))[-1])
        release.package_release()
        with zipfile.ZipFile(self.source / 'target/release' / release.SOURCE_PACKAGE) as archive:
            self.assertEqual(set(archive.namelist()), {'LICENSE', 'licenses/mpl-source/library.crate'})
            self.assertEqual(archive.read('licenses/mpl-source/library.crate'), b'source')



class AutomaticReleaseTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.source = Path(temp.name) / 'source'
        self.source.mkdir()
        self.output = Path(temp.name) / 'output'
        source = patch.object(release, 'SOURCE', self.source)
        source.start()
        self.addCleanup(source.stop)
        env = patch.dict(os.environ, {
            'RECOVERY': 'false',
            'GITHUB_OUTPUT': str(self.output),
            'GITHUB_REPOSITORY': 'owner/repo',
            'GITHUB_SERVER_URL': 'https://github.com',
        })
        env.start()
        self.addCleanup(env.stop)
        self.git('init', '-b', 'main')
        self.git('config', 'user.name', 'Test')
        self.git('config', 'user.email', 'test@example.com')
        self.manifest = self.source / 'Cargo.toml'
        self.lockfile = self.source / 'Cargo.lock'
        self.changelog = self.source / 'CHANGELOG.md'
        self.manifest.write_text('[package]\nname = "mind-pkm"\nversion = "0.34.2"\n')
        self.lockfile.write_text('[[package]]\nname = "mind-pkm"\nversion = "0.34.2"\n'
                                 '\n[[package]]\nname = "other"\nversion = "0.34.2"\n')
        self.changelog.write_text('# Changelog\n\n## 0.34.2\n')
        self.git('add', '.')
        self.commit('chore(release): 0.34.2')
        self.baseline = self.git('rev-parse', 'HEAD')
        self.remote = Path(temp.name) / 'remote.git'
        self.git('init', '--bare', '-b', 'main', str(self.remote))
        self.git('remote', 'add', 'origin', str(self.remote))
        self.git('tag', 'v0.34.2')
        self.git('push', 'origin', 'main', 'v0.34.2')

    def git(self, *args):
        return release.run('git', *args, cwd=self.source)

    def commit(self, message):
        self.git('commit', '--allow-empty', '-m', message)

    def prepare(self, info=({'draft': False}, set(release.ASSETS))):
        with patch.object(release, 'release_info', return_value=info):
            release.prepare()
        return dict(line.split('=') for line in self.output.read_text().splitlines())

    def test_docs_only_checks_without_preparing_a_release(self):
        self.commit('docs: update the guide')
        head = self.git('rev-parse', 'HEAD')
        self.assertEqual(self.prepare(), {
            'needed': 'false', 'new_commit': 'false', 'catch_up': 'false',
        })
        self.assertEqual(self.git('rev-parse', 'HEAD'), head)

    def test_fix_prepares_patch_and_updates_only_the_project_version(self):
        self.commit('fix(editor): retain the selection')
        self.assertEqual(self.prepare(), {
            'needed': 'true', 'new_commit': 'true', 'catch_up': 'false',
        })
        self.assertEqual(self.git('log', '-1', '--format=%s'), 'chore(release): 0.34.3')
        self.assertIn('version = "0.34.3"', self.manifest.read_text())
        self.assertIn('name = "other"\nversion = "0.34.2"', self.lockfile.read_text())
        self.assertIn('fix(editor): retain the selection', self.changelog.read_text())

    def test_feature_takes_precedence_over_fix(self):
        self.commit('feat: add page search')
        self.commit('fix: retain the selection')
        self.prepare()
        self.assertIn('version = "0.35.0"', self.manifest.read_text())

    def test_breaking_header_or_footer_overrides_feature(self):
        self.commit('feat: add page search')
        self.commit('refactor(storage)!: change the workspace layout')
        self.commit('fix: migrate the workspace\n\nBREAKING CHANGE: old layouts must migrate')
        self.prepare()
        self.assertIn('version = "1.0.0"', self.manifest.read_text())
        self.assertIn('### Breaking Changes', self.changelog.read_text())
        self.assertIn('refactor(storage)!:', self.changelog.read_text())
        self.assertIn('fix: migrate the workspace', self.changelog.read_text())

    def test_pending_release_uses_original_tag_then_rechecks_main(self):
        self.commit('fix: retain the selection')
        self.assertEqual(self.prepare(({'draft': True}, set())), {
            'needed': 'true', 'new_commit': 'false', 'catch_up': 'true',
        })
        self.assertEqual(self.git('rev-parse', 'HEAD'), self.baseline)

    def test_publishes_the_signed_release_commit_and_tag_together(self):
        self.commit('fix: retain the selection')
        self.prepare()
        head = self.git('rev-parse', 'HEAD')
        with patch.object(release, 'release_info', return_value=(None, set())), \
             patch.object(release, 'publish_release') as publish, \
             patch.object(release.sys, 'argv', ['release.py', 'publish', '--push-release-commit']):
            release.main()
        refs = self.git('ls-remote', 'origin', 'refs/heads/main', 'refs/tags/v0.34.3')
        self.assertEqual(refs.splitlines(), [f'{head}\trefs/heads/main',
                                             f'{head}\trefs/tags/v0.34.3'])
        publish.assert_called_once_with('v0.34.3', head, head, None, set())

    def test_concurrent_push_does_not_leave_an_unpublished_tag(self):
        self.commit('fix: retain the selection')
        source = self.git('rev-parse', 'HEAD')
        self.prepare()
        self.git('checkout', '--detach', source)
        self.commit('docs: advance main during the build')
        self.git('push', 'origin', 'HEAD:main')
        self.git('checkout', 'main')
        with patch.object(release, 'release_info', return_value=(None, set())), \
             patch.object(release, 'publish_release') as publish, \
             patch.object(release.sys, 'argv', ['release.py', 'publish', '--push-release-commit']):
            with self.assertRaises(release.subprocess.CalledProcessError):
                release.main()
        self.assertIsNone(release.tag_commit('v0.34.3'))
        publish.assert_not_called()


if __name__ == '__main__':
    unittest.main()
