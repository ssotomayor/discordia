const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

const artifacts = {
  android: ['Gromi-android-arm64.apk'],
  windows: ['Gromi-windows-portable.zip', 'Gromi-windows-setup.exe'],
  macos: ['Gromi-macos-arm64.dmg'],
  server: ['gromi-server-linux', 'gromi-server.exe', 'gromi-server-macos'],
};
const images = { server: 'Dockerfile', rendezvous: 'Dockerfile.rendezvous', 'push-relay': 'Dockerfile.push-relay' };
const desktop = ['windows', 'macos'];
const clients = [...desktop, 'android'];
const servers = ['server', 'docker:server'];
const all = [...Object.keys(artifacts), ...Object.keys(images).map(name => 'docker:' + name)];
const modules = fs.readFileSync(path.join(__dirname, '../client/src/features/mod.rs'), 'utf8');
const uiOnly = new Set([...modules.matchAll(/#\[cfg\(feature = "ui"\)\]\s+(?:pub(?:\(crate\))? )?mod (\w+);/g)].map(m => m[1]));

function affected(file) {
  if (/\.md$/i.test(file) || /^scripts\/test-|^[^/]+\/tests\//.test(file)) return [];
  if (/^(docs|site|\.agents|\.claude|\.devcontainer)\//.test(file) ||
      /^(\.gitignore|\.github\/workflows\/site\.yml)$/.test(file)) return [];
  if (/^(android-native|tools\/uniffi-bindgen)\/|^client\/(uniffi\.toml|src\/(android\.rs|update_android\.rs|ffi\/|headless\/))/.test(file)) return ['android'];
  const native = file.match(/^client\/src\/(?:rawmic|sysaudio|sysvideo)\/(android|windows|macos)(?:_gpu)?\.rs$/);
  if (native) return [native[1]];
  if (/^client\/(nsis\/|src\/windows_notifications[./])|^\.github\/(portable\/|actions\/setup-windows-nvenc\/)/.test(file)) return ['windows'];
  if (/^(bundle-macos\.sh|client\/(Info|Entitlements)\.plist)$/.test(file)) return ['macos'];
  const feature = file.match(/^client\/src\/features\/(\w+)[./]/);
  if ((feature && uiOnly.has(feature[1])) ||
      /^(grid-layout\/|client\/(assets\/|tailwind\.css|Dioxus\.toml|src\/app\.rs))/.test(file)) return desktop;
  if (file.startsWith('client/')) return clients;
  // Desktop embeds the server without its CLI. The standalone CLI includes rendezvous.
  if (file.startsWith('server/src/bin/')) return servers;
  if (file.startsWith('server/')) return [...servers, ...desktop];
  if (file.startsWith('rendezvous/')) return [...servers, 'docker:rendezvous'];
  if (file.startsWith('push-relay/')) return ['docker:push-relay'];
  if (file.startsWith('nostr/')) return [...clients, ...servers, 'docker:push-relay'];
  if (/^(agent|bot-sdk|gateway-common|image-policy)\//.test(file)) return [...clients, ...servers];
  for (const [name, dockerfile] of Object.entries(images)) if (file === dockerfile) return ['docker:' + name];
  if (file === '.dockerignore') return Object.keys(images).map(name => 'docker:' + name);
  return all; // Protocol, workspace dependencies, build tooling or unknown inputs.
}

function plan(files, dockerFiles = files) {
  const targets = new Set(files.flatMap(affected));
  const docker = new Set(dockerFiles.flatMap(affected));
  const result = Object.fromEntries(Object.keys(artifacts).map(name => [name, targets.has(name)]));
  result.files = Object.keys(artifacts).filter(name => targets.has(name)).flatMap(name => artifacts[name]);
  result.images = Object.entries(images).filter(([name]) => docker.has('docker:' + name))
    .map(([crate, dockerfile]) => ({ crate, dockerfile }));
  return result;
}

function run(cmd, args) {
  return execFileSync(cmd, args, { encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 }).trimEnd();
}

function changes(base, sha) {
  if (!base) return ['Cargo.toml']; // First publication.
  const commit = run('git', ['rev-parse', '--verify', '--end-of-options', base + '^{commit}']);
  return run('git', ['diff', '--no-renames', '--name-only', '-z', commit, sha, '--']).split('\0').filter(Boolean);
}

function history(env) {
  const api = (endpoint, query) => run('gh', ['api', 'repos/' + env.GITHUB_REPOSITORY + '/' + endpoint, '--jq', query]);
  return {
    // Everything since the last published tag, so a failed run's changes still ship.
    release() {
      const tag = api('releases?per_page=100',
        '[.[] | select(.draft == false) | .tag_name | select(test("^v0[.]1[.]0-pre[.][0-9]+$"))] | max_by(split(".")[-1] | tonumber) // empty');
      return changes(tag && 'refs/tags/' + tag, env.GITHUB_SHA);
    },
    images() {
      const previous = api('actions/workflows/ci.yml/runs?event=push&status=success&per_page=1&branch=' + env.GITHUB_REF_NAME,
        '.workflow_runs[0].head_sha // empty');
      return changes(previous, env.GITHUB_SHA);
    },
  };
}

function publication(env, since = history(env)) {
  if (!/^refs\/heads\/(master|main)$/.test(env.GITHUB_REF)) throw new Error('Publish only from main/master');
  if (env.GITHUB_EVENT_NAME === 'workflow_dispatch') {
    if (env.RELEASE_SCOPE === 'all') return plan(['Cargo.toml']);
    if (env.RELEASE_SCOPE !== 'changed') throw new Error('Unexpected release scope');
    // The push that brought these changes already built their images.
    return plan(since.release(), []);
  }
  if (env.GITHUB_EVENT_NAME !== 'push') throw new Error('Unexpected release event');
  return plan([], since.images());
}

function stage(expected, root = 'artifacts', destination = 'release') {
  if (!expected.length) throw new Error('Empty release');
  fs.mkdirSync(destination);
  for (const name of expected) {
    if (!Object.values(artifacts).flat().includes(name)) throw new Error('Unknown artifact ' + name);
    const platform = name.endsWith('.apk') ? 'android' : name.endsWith('-linux') ? 'linux'
      : name.endsWith('-macos') || name.endsWith('.dmg') ? 'macos' : 'windows';
    const dir = path.join(root, 'prerelease-' + platform);
    const source = /^gromi-server-(linux|macos)$/.test(name) ? 'gromi-server' : name;
    const matches = fs.readdirSync(dir, { recursive: true, withFileTypes: true })
      .filter(e => e.isFile() && e.name === source);
    if (matches.length !== 1) throw new Error('Expected one copy of ' + name);
    const file = path.join(matches[0].parentPath, source);
    if (!fs.statSync(file).size) throw new Error('Empty artifact ' + name);
    fs.copyFileSync(file, path.join(destination, name), fs.constants.COPYFILE_EXCL);
  }
}

module.exports = { plan, stage, changes, publication };
if (require.main === module) {
  if (process.argv[2] === 'stage') stage(JSON.parse(process.env.PLAN).files);
  else {
    const result = JSON.stringify(publication(process.env));
    console.log(result);
    fs.appendFileSync(process.env.GITHUB_OUTPUT, 'plan=' + result + '\n');
    if (process.env.GITHUB_STEP_SUMMARY) {
      const { files, images } = JSON.parse(result);
      const selected = [...files, ...images.map(i => 'Docker · ' + i.crate)];
      fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, '## Release targets\n\n' +
        (selected.length ? selected.map(name => '- ' + name).join('\n') : 'No builds to publish.') + '\n');
    }
  }
}
