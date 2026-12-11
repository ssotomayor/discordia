const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const { test } = require('node:test');
const script = fs.readFileSync(`${__dirname}/../assets/backdrop-press.js`, 'utf8');

function fixture() {
  const listeners = {};
  const window = {
    addEventListener(name, fn, capture) {
      assert.equal(capture, true);
      (listeners[name] ||= []).push(fn);
    },
  };
  window.window = window;
  vm.runInNewContext(script, window);
  const el = classes => ({ classList: { contains: c => classes.includes(c) } });
  const fire = (name, target) => {
    let stopped = false;
    for (const fn of listeners[name] || []) fn({ target, stopPropagation() { stopped = true; } });
    return !stopped;
  };
  return { el, fire };
}

test('a press and release on the backdrop still closes the dialog', () => {
  const { el, fire } = fixture();
  const backdrop = el(['dxf-backdrop-in']);
  fire('mousedown', backdrop);
  assert.equal(fire('click', backdrop), true);
});

test('a release on the backdrop after a press inside the dialog does not close it', () => {
  const { el, fire } = fixture();
  const backdrop = el(['dxf-backdrop-in']);
  fire('mousedown', el([]));
  assert.equal(fire('click', backdrop), false);
});

test('clicks elsewhere pass untouched', () => {
  const { el, fire } = fixture();
  const button = el([]);
  fire('mousedown', el(['dxf-backdrop-in']));
  assert.equal(fire('click', button), true);
});
