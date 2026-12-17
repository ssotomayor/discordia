const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { plan, stage, publication } = require('./release-plan.cjs');

for (const [input, builds, images] of [
  ['android-native/app/src/main/Main.kt', ['android'], []],
  ['client/src/sysvideo/android.rs', ['android'], []],
  ['client/src/sysaudio/macos.rs', ['macos'], []],
  ['client/src/windows_notifications.rs', ['windows'], []],
  ['client/src/features/chat.rs', ['windows', 'macos'], []],
  ['client/src/features/dm_call_actor.rs', ['android', 'windows', 'macos'], []],
  ['client/src/version.rs', ['android', 'windows', 'macos'], []],
  ['server/src/bin/discordia-server/main.rs', ['server'], ['server']],
  ['server/src/media.rs', ['windows', 'macos', 'server'], ['server']],
  ['rendezvous/src/lib.rs', ['server'], ['server', 'rendezvous']],
  ['push-relay/src/lib.rs', [], ['push-relay']],
  ['site/components/Downloads.tsx', [], []],
  ['docs/MAP.md', [], []],
  ['scripts/test-chat-scroll.cjs', [], []],
  ['client/tests/fixtures/optimized-profile.gif', [], []],
  ['protocol/src/lib.rs', ['android', 'windows', 'macos', 'server'], ['server', 'rendezvous', 'push-relay']],
]) {
  test(input, () => {
    const selection = plan([input]);
    assert.deepEqual(Object.keys(selection).filter(k => selection[k] === true), builds);
    assert.deepEqual(selection.images.map(i => i.crate), images);
  });
}

test('manual releases and unknown dependencies build everything, never from PRs or topic branches', () => {
  const env = { GITHUB_EVENT_NAME: 'workflow_dispatch', GITHUB_REF: 'refs/heads/master' };
  const full = publication(env);
  assert.equal(full.files.length, 7);
  assert.equal(full.images.length, 3);
  assert.deepEqual(plan(['unknown-input']), full);
  assert.throws(() => publication({ ...env, GITHUB_REF: 'refs/heads/topic' }));
  assert.throws(() => publication({ ...env, GITHUB_EVENT_NAME: 'pull_request' }));
});

test('combine platform changes and track Docker deployments independently', () => {
  const mixed = plan(['client/nsis/a', 'android-native/b', 'client/nsis/c'], ['Dockerfile.rendezvous']);
  assert.equal(mixed.files.length, 3);
  assert.equal(mixed.macos, false);
  assert.deepEqual(mixed.images.map(i => i.crate), ['rendezvous']);
});

test('stage exactly the selected outputs and fail closed on missing, empty or duplicate files', t => {
  const root = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'discordia-plan-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const files = plan(['Cargo.lock']).files;
  function artifact(platform, file, data = 'binary') {
    const dir = path.join(root, 'prerelease-' + platform);
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, file), data);
  }
  artifact('linux', 'discordia-server');
  artifact('macos', 'discordia-server');
  artifact('windows', 'discordia-server.exe');
  for (const file of files.filter(f => f.startsWith('Discordia-'))) artifact(file.split('-')[1], file);
  const output = name => path.join(root, name);
  stage(files, root, output('full'));
  assert.deepEqual(fs.readdirSync(output('full')).sort(), [...files].sort());
  const apk = plan(['android-native/app']).files;
  stage(apk, root, output('android'));
  assert.deepEqual(fs.readdirSync(output('android')), apk);
  artifact('android', apk[0], '');
  assert.throws(() => stage(apk, root, output('empty')), /Empty artifact/);
  artifact('android/nested', apk[0]);
  assert.throws(() => stage(apk, root, output('duplicate')), /Expected one/);
  assert.throws(() => stage(apk, output('missing'), output('fail')));
  assert.throws(() => stage([], root, output('none')));
});
