import importlib.util
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('release', Path(__file__).with_name('release.py'))
release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(release)


class ReleaseStateTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.source = Path(self.temp.name)
        (self.source / 'Cargo.toml').write_text('[package]\nversion = "1.2.3"\n')
        self.patches = [patch.object(release, 'SOURCE', self.source),
                        patch.object(release, 'run', return_value='a' * 40),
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


if __name__ == '__main__':
    unittest.main()
