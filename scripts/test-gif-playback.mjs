import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import vm from 'node:vm';

const source = readFileSync(new URL('../client/assets/gif-playback.js', import.meta.url), 'utf8');
const gif = 'data:image/gif;base64,R0lGODlh';

function fixture({ hover = false, loaded = true, remote = false, focused = true, idle = 'now', attachment } = {}) {
  const timers = new Map();
  let now = 0;
  const idleQueue = [];
  const canvases = [];
  const listeners = new Map(), pageListeners = new Map(), windowListeners = new Map(), observed = new Set();
  const remoteUrl = typeof remote === 'string' ? remote : 'https://example.com/avatar.gif';
  const attrs = new Map([['src', remote ? remoteUrl : gif]]);
  if (attachment) {
    attrs.delete('src');
    attrs.set('data-chat-src', attachment);
  }
  if (hover) attrs.set('data-gif-hover', 'true');
  let intersections, mutations, posters = 0;
  const img = {
    complete: loaded, naturalWidth: 512, naturalHeight: 512, isConnected: true,
    getAttribute: key => attrs.get(key) ?? null,
    setAttribute: (key, value) => attrs.set(key, value),
    hasAttribute: key => attrs.has(key),
    matches: selector => selector === 'img', closest: () => null,
    querySelectorAll: () => [],
    addEventListener: (name, listener) => listeners.set(name, listener),
    removeEventListener: name => listeners.delete(name),
  };
  const document = {
    hidden: false, documentElement: {}, querySelectorAll: () => [img],
    hasFocus: () => focused,
    addEventListener: (name, listener) => pageListeners.set(name, listener),
    createElement: () => {
      const canvas = {
      getContext: () => ({ drawImage() {} }),
      toDataURL() {
        if (remote) throw new Error('tainted');
        posters++;
        return `data:image/png;base64,poster${posters}`;
      },
      };
      canvases.push(canvas);
      return canvas;
    },
  };
  vm.runInNewContext(source, {
    setTimeout(fn, delay) { timers.set(fn, now + delay); return fn; },
    clearTimeout(fn) { timers.delete(fn); },
    window: {
      addEventListener: (name, listener) => windowListeners.set(name, listener),
      devicePixelRatio: 2,
      requestIdleCallback: callback => (idle === 'now' ? callback() : idleQueue.push(callback)),
    },
    document,
    IntersectionObserver: class {
      constructor(callback) { intersections = callback; }
      observe(target) { observed.add(target); }
      unobserve(target) { observed.delete(target); }
    },
    MutationObserver: class {
      constructor(callback) { mutations = callback; }
      observe() {}
    },
  });
  return {
    scroll(id = 'dxf-chat-scroll') { pageListeners.get('scroll')({ target: { id } }); },
    advance(ms) {
      now += ms;
      for (const [fn, at] of timers) if (at <= now) { timers.delete(fn); fn(); }
    },
    img, attrs, document, listeners, observed, posters: () => posters, canvases,
    runIdle() { idleQueue.splice(0).forEach(callback => callback()); },
    visible(value) { intersections([{ target: img, isIntersecting: value, intersectionRatio: value ? 1 : 0 }]); },
    mutate() { mutations([{ type: 'attributes', target: img }]); },
    hidden(value) { document.hidden = value; pageListeners.get('visibilitychange')(); },
    focus(value) { focused = value; windowListeners.get(value ? 'focus' : 'blur')(); },
  };
}

test('chat plays only after 300ms from the last scroll and drops offscreen sources', () => {
  const attachment = '/image-data/a.gif';
  const f = fixture({ attachment });
  const empty = f.attrs.get('src');
  assert.ok(empty && !empty.includes(attachment));
  f.scroll();
  f.visible(true);
  f.mutate();
  assert.equal(f.attrs.get('src'), attachment + '?still');
  f.advance(299);
  f.scroll();
  f.advance(299);
  assert.equal(f.attrs.get('src'), attachment + '?still');
  f.advance(1);
  assert.equal(f.attrs.get('src'), attachment);
  f.scroll('other');
  assert.equal(f.attrs.get('src'), attachment);
  f.scroll();
  assert.equal(f.attrs.get('src'), attachment + '?still');
  f.visible(false);
  f.advance(300);
  assert.equal(f.attrs.get('src'), empty);
  assert.equal(f.posters(), 0);
});

test('visible chat GIFs stay static without focus even when the scroll timer fires', () => {
  for (const [attachment, still] of [
    ['/image-data/a.gif', '/image-data/a.gif?still'],
    ['https://media.giphy.com/media/abc/200.webp', 'https://media.giphy.com/media/abc/200_s.gif'],
  ]) {
    const f = fixture({ attachment });
    f.visible(true);
    assert.equal(f.attrs.get('src'), attachment);
    f.focus(false);
    assert.equal(f.attrs.get('src'), still);
    f.scroll();
    f.advance(300);
    assert.equal(f.attrs.get('src'), still);
    f.scroll();
    f.focus(true);
    f.advance(299);
    assert.equal(f.attrs.get('src'), still);
    f.advance(1);
    assert.equal(f.attrs.get('src'), attachment);
    f.hidden(true);
    f.focus(false);
    f.hidden(false);
    assert.equal(f.attrs.get('src'), still);
  }
});

test('still images release the displayed resource when hidden and restore the latest source', () => {
  const f = fixture({ attachment: '/image-data/p.jpg' });
  const empty = f.attrs.get('src');
  f.visible(true);
  f.scroll();
  assert.equal(f.attrs.get('src'), '/image-data/p.jpg');
  f.hidden(true);
  assert.equal(f.attrs.get('src'), empty);
  f.attrs.set('data-chat-src', '/image-data/q.png');
  f.mutate();
  f.visible(true);
  assert.equal(f.attrs.get('src'), empty);
  f.hidden(false);
  assert.equal(f.attrs.get('src'), '/image-data/q.png');
  f.visible(false);
  assert.equal(f.attrs.get('src'), empty);
});

test('a pending resume does not restart a detached Giphy embed', () => {
  const f = fixture({ attachment: 'https://media.giphy.com/media/abc/200.webp' });
  f.visible(true);
  f.scroll();
  f.img.isConnected = false;
  f.mutate();
  f.advance(300);
  assert.equal(f.observed.size, 0);
  assert.equal(f.listeners.size, 0);
  assert.doesNotMatch(f.attrs.get('src'), /giphy\.com/);
});

test('guild icons animate only while hovered and visible', () => {
  const f = fixture({ hover: true });
  const poster = f.attrs.get('src');
  assert.match(poster, /^data:image\/png/);
  f.visible(true);
  assert.equal(f.attrs.get('src'), poster);
  f.listeners.get('mouseenter')();
  assert.equal(f.attrs.get('src'), gif);
  f.visible(false);
  assert.equal(f.attrs.get('src'), poster);
  f.visible(true);
  assert.equal(f.attrs.get('src'), gif);
  f.listeners.get('mouseleave')();
  assert.equal(f.attrs.get('src'), poster);
});

test('banners and chat GIFs resume on visibility without hover', () => {
  const f = fixture();
  f.visible(true);
  assert.equal(f.attrs.get('src'), gif);
  f.visible(false);
  assert.match(f.attrs.get('src'), /^data:image\/png/);
  f.visible(true);
  assert.equal(f.attrs.get('src'), gif);
  assert.equal(f.posters(), 1);
});

test('hidden windows stop GIFs and restore only visible ones', () => {
  const f = fixture();
  f.visible(true);
  f.hidden(true);
  assert.match(f.attrs.get('src'), /^data:image\/png/);
  f.hidden(false);
  assert.equal(f.attrs.get('src'), gif);
  f.visible(false);
  f.hidden(true);
  f.hidden(false);
  assert.match(f.attrs.get('src'), /^data:image\/png/);
});

test('poster writes do not replace the original or regenerate posters', () => {
  const f = fixture();
  f.mutate();
  f.mutate();
  f.visible(true);
  f.mutate();
  assert.equal(f.attrs.get('src'), gif);
  assert.equal(f.posters(), 1);
});

test('a replaced image gets its own poster and animation source', () => {
  const f = fixture();
  const replacement = `${gif}AAAA`;
  f.attrs.set('src', replacement);
  f.mutate();
  assert.equal(f.posters(), 2);
  f.visible(true);
  assert.equal(f.attrs.get('src'), replacement);
  f.attrs.set('src', 'data:image/png;base64,static');
  f.mutate();
  assert.equal(f.observed.size, 0);
  assert.equal(f.listeners.size, 0);
});

test('removed images release observers and handlers', () => {
  const f = fixture();
  f.img.isConnected = false;
  f.mutate();
  assert.equal(f.observed.size, 0);
  assert.equal(f.listeners.size, 0);
});

test('images still loading are frozen after load', () => {
  const f = fixture({ loaded: false, hover: true });
  assert.equal(f.attrs.get('src'), gif);
  f.visible(true);
  f.img.complete = true;
  f.listeners.get('load')();
  assert.match(f.attrs.get('src'), /^data:image\/png/);
});

test('remote GIFs without CORS remain usable', () => {
  const f = fixture({ remote: true });
  f.visible(true);
  f.visible(false);
  assert.equal(f.attrs.get('src'), 'https://example.com/avatar.gif');
});

test('banners, stickers and chat GIFs pause when a visible window loses focus', () => {
  const f = fixture();
  f.visible(true);
  assert.equal(f.attrs.get('src'), gif);
  f.focus(false);
  assert.equal(f.document.hidden, false);
  assert.match(f.attrs.get('src'), /^data:image\/png/);
  f.mutate();
  f.listeners.get('load')();
  f.visible(true);
  assert.match(f.attrs.get('src'), /^data:image\/png/);
  f.focus(true);
  assert.equal(f.attrs.get('src'), gif);
});

test('regaining focus never resumes an offscreen or hidden GIF', () => {
  const f = fixture();
  f.visible(true);
  f.focus(false);
  f.visible(false);
  f.focus(true);
  assert.match(f.attrs.get('src'), /^data:image\/png/);
  f.hidden(true);
  f.visible(true);
  f.focus(false);
  f.focus(true);
  assert.match(f.attrs.get('src'), /^data:image\/png/);
});

test('GIFs loaded in an unfocused window stay paused until focus returns', () => {
  const f = fixture({ focused: false, loaded: false });
  f.visible(true);
  f.img.complete = true;
  f.listeners.get('load')();
  assert.match(f.attrs.get('src'), /^data:image\/png/);
  f.focus(true);
  assert.equal(f.attrs.get('src'), gif);
});

test('guild hover cannot resume an animation in an unfocused window', () => {
  const f = fixture({ hover: true });
  f.visible(true);
  f.listeners.get('mouseenter')();
  assert.equal(f.attrs.get('src'), gif);
  f.focus(false);
  f.listeners.get('mouseenter')();
  assert.match(f.attrs.get('src'), /^data:image\/png/);
});

test('Giphy GIFs pause when a visible window loses focus and resume on focus', () => {
  const f = fixture({ remote: 'https://media.giphy.com/media/xyz/giphy.gif' });
  f.visible(true);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/giphy.gif');
  f.focus(false);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/giphy_s.gif');
  f.focus(true);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/giphy.gif');
  assert.equal(f.posters(), 0);
});

test('Giphy GIFs pause off screen and do not resume when unfocused', () => {
  const f = fixture({ remote: 'https://media.giphy.com/media/xyz/giphy.gif' });
  f.visible(true);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/giphy.gif');
  f.visible(false);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/giphy_s.gif');
  f.focus(false);
  f.focus(true);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/giphy_s.gif');
  f.visible(true);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/giphy.gif');
  assert.equal(f.posters(), 0);
});

test('Giphy GIFs preserve query parameters in still poster', () => {
  const f = fixture({ remote: 'https://media.giphy.com/media/xyz/giphy.gif?cid=abc&rid=giphy.gif&ct=g' });
  f.visible(true);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/giphy.gif?cid=abc&rid=giphy.gif&ct=g');
  f.focus(false);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/giphy_s.gif?cid=abc&rid=giphy.gif&ct=g');
  assert.equal(f.posters(), 0);
});

test('Giphy static input resolves to animated source when visible and focused', () => {
  const f = fixture({ remote: 'https://media.giphy.com/media/xyz/giphy_s.gif' });
  f.visible(true);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/giphy.gif');
  f.focus(false);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/giphy_s.gif');
});

test('Giphy WebP embeds pause to still GIF on loss of focus', () => {
  const f = fixture({ remote: 'https://media.giphy.com/media/xyz/200.webp' });
  f.visible(true);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/200.webp');
  f.focus(false);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/200_s.gif');
  f.focus(true);
  assert.equal(f.attrs.get('src'), 'https://media.giphy.com/media/xyz/200.webp');
});

test('posters wait for idle time and are drawn at the size shown', () => {
  const f = fixture({ hover: true, idle: 'queued' });
  assert.equal(f.posters(), 0, 'nothing is drawn while the page is being updated');
  assert.equal(f.attrs.get('src'), gif);
  f.img.clientWidth = 40;
  f.runIdle();
  assert.equal(f.posters(), 1);
  assert.match(f.attrs.get('src'), /^data:image\/png/);
  assert.deepEqual([f.canvases[0].width, f.canvases[0].height], [0, 0], 'the canvas is released');
});

test('a poster is never drawn for an image gone before the page was idle', () => {
  const f = fixture({ hover: true, idle: 'queued' });
  f.img.isConnected = false;
  f.runIdle();
  assert.equal(f.posters(), 0);
});
