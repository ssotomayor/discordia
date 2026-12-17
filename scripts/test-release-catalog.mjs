import { test } from 'node:test';
import assert from 'node:assert/strict';
import { catalog, downloads } from '../site/lib/catalog.ts';

function release(n, files) {
  return {
    tag_name: 'v0.1.0-pre.' + n, published_at: '2026-01-01', html_url: 'release/' + n,
    assets: files.flatMap(file => [file, file + '.minisig']).map(name =>
      ({ name, browser_download_url: n + '/' + name, size: 10 })),
  };
}

test('each download and its signature use the same newest signed release', () => {
  const apk = 'Discordia-android-arm64.apk';
  const incomplete = release(101, downloads);
  incomplete.assets = incomplete.assets.filter(a => !a.name.endsWith('.minisig'));
  const result = catalog([
    release(99, downloads), release(100, [apk]), incomplete,
    { ...release(102, downloads), draft: true }, release(103, ['discordia-server-linux']),
  ]);
  assert.equal(result.tag_name, 'v0.1.0-pre.100');
  assert.equal(result.assets.length, downloads.length * 2);
  for (const asset of result.assets) {
    const n = asset.name.startsWith(apk) ? 100 : 99;
    assert.equal(asset.tag_name, 'v0.1.0-pre.' + n);
    assert.equal(asset.browser_download_url, n + '/' + asset.name);
  }
  assert.equal(catalog([incomplete]), null);
});
