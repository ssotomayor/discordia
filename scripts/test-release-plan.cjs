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
  ['server/src/bin/gromi-server/main.rs', ['server'], ['server']],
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

test('a full manual release and unknown dependencies build everything, never from PRs or topic branches', () => {
  const env = { GITHUB_EVENT_NAME: 'workflow_dispatch', GITHUB_REF: 'refs/heads/master', RELEASE_SCOPE: 'all' };
  const full = publication(env);
  assert.equal(full.files.length, 7);
  assert.equal(full.images.length, 3);
  assert.deepEqual(plan(['unknown-input']), full);
  assert.throws(() => publication({ ...env, GITHUB_REF: 'refs/heads/topic' }));
  assert.throws(() => publication({ ...env, GITHUB_EVENT_NAME: 'pull_request' }));
  assert.throws(() => publication({ ...env, RELEASE_SCOPE: '' }));
});

test('a push refreshes images and publishes no download; only a manual run does', () => {
  const since = { release: () => ['client/nsis/a', 'Dockerfile'], images: () => ['client/nsis/a', 'Dockerfile'] };
  const pushed = publication({ GITHUB_EVENT_NAME: 'push', GITHUB_REF: 'refs/heads/master' }, since);
  assert.deepEqual(pushed.files, []);
  assert.equal(pushed.windows, false);
  assert.deepEqual(pushed.images.map(i => i.crate), ['server']);
  const manual = publication({ GITHUB_EVENT_NAME: 'workflow_dispatch', GITHUB_REF: 'refs/heads/master', RELEASE_SCOPE: 'changed' }, since);
  assert.deepEqual(manual.files, ['Gromi-windows-portable.zip', 'Gromi-windows-setup.exe']);
  assert.deepEqual(manual.images, []);
});

test('combine platform changes and track Docker deployments independently', () => {
  const mixed = plan(['client/nsis/a', 'android-native/b', 'client/nsis/c'], ['Dockerfile.rendezvous']);
  assert.equal(mixed.files.length, 3);
  assert.equal(mixed.macos, false);
  assert.deepEqual(mixed.images.map(i => i.crate), ['rendezvous']);
});

test('stage exactly the selected outputs and fail closed on missing, empty or duplicate files', t => {
  const root = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'gromi-plan-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const files = plan(['Cargo.lock']).files;
  function artifact(platform, file, data = 'binary') {
    const dir = path.join(root, 'prerelease-' + platform);
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, file), data);
  }
  artifact('linux', 'gromi-server');
  artifact('macos', 'gromi-server');
  artifact('windows', 'gromi-server.exe');
  for (const file of files.filter(f => f.startsWith('Gromi-'))) artifact(file.split('-')[1], file);
  const output = name => path.join(root, name);
  stage(files, root, output('full'));
  assert.deepEqual(fs.readdirSync(output('full')).sort(), [...files].sort());
  // Windows and macOS jobs each produce a client, a server, or both.
  // Exercise every non-empty combination with the unselected files absent.
  const inputs = ['android-native/app', 'client/nsis/setup', 'bundle-macos.sh', 'server/src/bin/main.rs'];
  for (let mask = 1; mask < 16; mask++) {
    const wanted = plan(inputs.filter((_, i) => mask & (1 << i))).files;
    const source = output('source-' + mask);
    for (const name of wanted) {
      const os = name.endsWith('-linux') ? 'linux' : name.includes('macos') ? 'macos'
        : name.endsWith('.apk') ? 'android' : 'windows';
      const dir = path.join(source, 'prerelease-' + os, 'target', 'release');
      fs.mkdirSync(dir, { recursive: true });
      const raw = name.startsWith('gromi-server-') ? 'gromi-server' : name;
      fs.writeFileSync(path.join(dir, raw), name);
    }
    const dest = output('release-' + mask);
    stage(wanted, source, dest);
    assert.deepEqual(fs.readdirSync(dest).sort(), [...wanted].sort());
    for (const name of wanted) assert.equal(fs.readFileSync(path.join(dest, name), 'utf8'), name);
  }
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
