import importlib.util
import json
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
             patch.object(release, 'mark_release_pr_tagged') as mark_tagged, \
             patch.object(release.sys, 'argv', ['release.py', 'publish']), \
             patch.dict(os.environ, {'RECOVERY': 'true', 'GITHUB_REPOSITORY': 'owner/repo'}):
            release.main()
        command.assert_any_call('gh', 'release', 'upload', 'v1.2.3',
                                str(release.ASSETS['codesign.cer']))
        command.assert_any_call('gh', 'release', 'edit', 'v1.2.3',
                                '--draft=false', '--latest=false')
        self.assertEqual(command.call_count, 2)
        mark_tagged.assert_called_once_with('v1.2.3', 'a' * 40)

    def test_complete_release_syncs_pr_for_tag_commit_without_republishing(self):
        state = ('v1.2.3', 'a' * 40, 'b' * 40, {'draft': False},
                 set(release.ASSETS), False)
        with patch.object(release, 'state', return_value=state), \
             patch.object(release, 'run') as command, \
             patch.object(release, 'mark_release_pr_tagged') as mark_tagged, \
             patch.object(release.sys, 'argv', ['release.py', 'publish']), \
             patch.dict(os.environ, {'GITHUB_REPOSITORY': 'owner/repo'}):
            release.main()
        command.assert_not_called()
        mark_tagged.assert_called_once_with('v1.2.3', 'b' * 40)


class ReleasePrLabelTest(unittest.TestCase):
    def setUp(self):
        self.commit = 'b' * 40
        self.pr = {
            'number': 13,
            'merged_at': '2026-12-04T12:21:58Z',
            'merge_commit_sha': self.commit,
            'base': {'ref': 'main'},
            'title': 'chore(main): release 1.2.3',
            'labels': [{'name': release.PENDING_LABEL}],
        }
        env = patch.dict(os.environ, {'GITHUB_REPOSITORY': 'owner/repo'})
        env.start()
        self.addCleanup(env.stop)

    def test_creates_missing_label_then_adds_it_before_removing_pending(self):
        added = json.dumps([{'name': release.TAGGED_LABEL}, *self.pr['labels']])
        with patch.object(release, 'api', side_effect=[[self.pr], None]) as api, \
             patch.object(release, 'run', side_effect=['', added, '']) as command:
            release.mark_release_pr_tagged('v1.2.3', self.commit)
        self.assertEqual(api.call_args_list[0].args,
                         (f'/repos/owner/repo/commits/{self.commit}/pulls?per_page=100',))
        self.assertEqual([call.args[2:5] for call in command.call_args_list], [
            ('--method', 'POST', 'repos/owner/repo/labels'),
            ('--method', 'POST', 'repos/owner/repo/issues/13/labels'),
            ('--method', 'DELETE',
             'repos/owner/repo/issues/13/labels/autorelease%3A%20pending'),
        ])

    def test_retry_removes_pending_when_tagged_is_already_present(self):
        self.pr['labels'].append({'name': release.TAGGED_LABEL})
        with patch.object(release, 'api', return_value=[self.pr]), \
             patch.object(release, 'run') as command:
            release.mark_release_pr_tagged('v1.2.3', self.commit)
        command.assert_called_once_with(
            'gh', 'api', '--method', 'DELETE',
            'repos/owner/repo/issues/13/labels/autorelease%3A%20pending')

    def test_ignores_unrelated_prs_and_prs_without_pending(self):
        related = [
            {**self.pr, 'merged_at': None},
            {**self.pr, 'merge_commit_sha': 'c' * 40},
            {**self.pr, 'base': {'ref': 'other'}},
            {**self.pr, 'title': 'chore(main): release 1.2.4'},
            {**self.pr, 'labels': [{'name': release.TAGGED_LABEL}]},
        ]
        with patch.object(release, 'api', return_value=related), \
             patch.object(release, 'run') as command:
            release.mark_release_pr_tagged('v1.2.3', self.commit)
        command.assert_not_called()

    def test_keeps_pending_if_github_does_not_add_tagged_label(self):
        with patch.object(release, 'api', side_effect=[[self.pr], {'name': release.TAGGED_LABEL}]), \
             patch.object(release, 'run', return_value=json.dumps(self.pr['labels'])) as command:
            with self.assertRaisesRegex(RuntimeError, 'Could not add'):
                release.mark_release_pr_tagged('v1.2.3', self.commit)
        command.assert_called_once()


if __name__ == '__main__':
    unittest.main()
