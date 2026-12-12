const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, '../src/features/screenshare.rs'), 'utf8');
const script = source.split('const SCREEN_JS: &str = r#"')[1].split('"#;')[0]
  .replace('return { connect: connect', 'return { testTracks: tracks, testAudioTracks: audioTracks, testSetBrowserCapture(on) { localShareVideoTrack = on ? {} : null; }, connect: connect');

function element(kind) {
  return {
    kind, style: {}, children: [], attributes: {}, listeners: {},
    addEventListener(name, fn) { this.listeners[name] = fn; },
    dispatch(name) { this.listeners[name]?.(); },
    appendChild(child) { child.parent = this; this.children.push(child); },
    querySelectorAll(selector) { return this.children.filter(child => child.kind === selector); },
    setAttribute(key, value) { this.attributes[key] = value; },
    getAttribute(key) { return this.attributes[key]; },
    removeAttribute(key) { delete this.attributes[key]; },
    remove() { this.removed = true; if (this.parent) this.parent.children = this.parent.children.filter(child => child !== this); },
  };
}

function media(f, room, identity) {
  f.bridge.setInlineScreens([identity]);
  f.bridge.setStreamVolume(1, identity);
  const container = element('div');
  const id = `screenshare-viewer-${identity}`;
  f.containers.set(id, container);
  const track = kind => ({ kind, elements: [], detached: [],
    attach() { const el = element(kind); this.elements.push(el); return el; },
    detach(el) { this.detached.push(el); }, setVolume() {},
  });
  const video = track('video'), audio = track('audio');
  room.emit('TrackSubscribed', video, { source: 'screen_share' }, { identity });
  room.emit('TrackSubscribed', audio, { source: 'screen_share' }, { identity });
  f.bridge.attach(identity, id, 'screen');
  assert.equal(container.children.length, 1);
  assert.equal(audio.elements.length, 1);
  return { video, audio, container };
}

function deferred() {
  let resolve, reject;
  const promise = new Promise((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}

function fixture({ encrypted = false, constructorFailure = false } = {}) {
  const messages = [], rooms = [], timers = [], workers = [];
  let now = 1000;
  const containers = new Map(), body = element('body');
  class Room {
    constructor() {
      if (constructorFailure) throw new Error('SDK initialization failed');
      this.handlers = new Map();
      this.join = deferred();
      this.keySetup = deferred();
      this.disconnects = 0;
      this.remoteParticipants = new Map();
      this.localParticipant = {
        identity: 'self', trackPublications: new Map(),
        async setScreenShareEnabled() {}, async unpublishTrack() {},
        published: [],
        async publishTrack(track) { this.published.push(track); return { track }; },
      };
      rooms.push(this);
    }
    on(name, callback) { this.handlers.set(name, callback); }
    connect() { this.joined = true; return this.join.promise; }
    setE2EEEnabled(on) { this.e2eeEnabled = on; return this.keySetup.promise; }
    disconnect() { this.disconnects++; return this.leave ? this.leave.promise : Promise.resolve(); }
    emit(name, ...values) { this.handlers.get(name)?.(...values); }
  }
  const RoomEvent = Object.fromEntries(['EncryptionError', 'Disconnected', 'ConnectionStateChanged',
    'TrackPublished', 'TrackSubscribed', 'TrackUnsubscribed', 'LocalTrackPublished', 'LocalTrackUnpublished']
    .map(name => [name, name]));
  const context = {
    window: { LivekitClient: { Room, RoomEvent, Track: { Source: { Camera: 'camera' } } }, postMessage(m) { messages.push(m); } },
    document: { body, getElementById(id) { return containers.get(id) || null; } },
    navigator: { mediaDevices: { addEventListener() {} } },
    Date: { now: () => now },
    setTimeout(fn, ms) { timers.push({ fn, ms }); }, clearTimeout() {},
    console: { log() {}, warn() {}, error() {} },
  };
  if (encrypted) {
    context.window.__dxfE2eeWorkerSrc = 'test worker';
    context.window.LivekitClient.ExternalE2EEKeyProvider = class {};
    context.Blob = Blob;
    context.URL = { createObjectURL() { return 'blob:test'; }, revokeObjectURL() {} };
    context.Worker = class {
      constructor() { workers.push(this); }
      postMessage() {}
      terminate() { this.terminated = true; }
    };
  }
  vm.runInNewContext(script, context);
  return { window: context.window, bridge: context.window.dxScreen, rooms, messages, timers, workers, containers, body,
    devices: context.navigator.mediaDevices, advance(ms) { now += ms; } };
}

async function settle() { for (let i = 0; i < 20; i++) await Promise.resolve(); }

(async () => {
  {
    const f = fixture();
    const join = f.bridge.connect('wss://test', 'token', null, false, 90);
    await settle();
    const room = f.rooms[0];
    room.emit('Disconnected', 'lost');
    room.join.reject(new Error('late join failure'));
    await join;
    assert.deepEqual(f.messages.filter(m => m.__dxf === 'screen-room-state').map(m => m.status), ['retry']);
  }
  {
    const f = fixture();
    const join = f.bridge.connect('wss://test', 'token', null, false, 91);
    await settle();
    const room = f.rooms[0];
    room.join.resolve();
    await join;
    const picker = deferred();
    f.devices.getDisplayMedia = () => picker.promise;
    const start = f.bridge.requestAndStartShare({});
    await f.bridge.stopShare();
    let stopped = false;
    picker.resolve({ getTracks: () => [{ stop() { stopped = true; } }] });
    await start;
    assert.ok(stopped);
    assert.equal(room.localParticipant.published.length, 0);
    const tracks = [];
    f.devices.getDisplayMedia = async () => {
      const video = { kind: 'video', stop() {}, getSettings() { return {}; },
        addEventListener(_, fn) { this.ended = fn; }, async applyConstraints() {} };
      tracks.push(video);
      return { getTracks: () => [video], getVideoTracks: () => [video], getAudioTracks: () => [] };
    };
    await f.bridge.requestAndStartShare({ audio: false });
    await f.bridge.stopShare();
    await f.bridge.requestAndStartShare({ audio: false });
    assert.equal(room.localParticipant.published.length, 2);
    tracks[0].ended();
    room.emit('LocalTrackUnpublished', { track: tracks[0], source: 'screen_share' });
    assert.ok(!f.messages.some(m => m.__dxf === 'screen-share-ended'));
    tracks[1].ended();
    assert.equal(f.messages.at(-1).__dxf, 'screen-share-ended');
    await f.bridge.stopShare();
    const publish = deferred();
    let unpublished;
    room.localParticipant.publishTrack = () => publish.promise;
    room.localParticipant.unpublishTrack = async track => { unpublished = track; };
    const late = f.bridge.requestAndStartShare({ audio: false });
    await settle();
    await f.bridge.stopShare();
    publish.resolve({ track: tracks[2] });
    await late;
    assert.equal(unpublished, tracks[2]);
    assert.equal(f.messages.filter(m => m.__dxf === 'share-started').length, 2);
    f.window.__dxfNativeCapture = true;
    delete f.devices.getDisplayMedia;
    const before = f.messages.length;
    await f.bridge.requestAndStartShare({});
    tracks[1].ended();
    assert.equal(f.messages.length, before);
  }
  {
    const f = fixture();
    const failed = f.bridge.connect('wss://test', 'token', null, false, 100);
    await settle();
    const old = f.rooms[0];
    old.leave = deferred();
    old.join.reject(new Error('signaling failed'));
    await settle();
    assert.equal(f.messages.at(-1).status, 'retry', 'a failed join must report before waiting for teardown');
    const replacement = f.bridge.connect('wss://next', 'token', null, false, 101);
    await settle(); f.rooms[1].join.resolve(); await replacement;
    const before = f.messages.length;
    old.leave.resolve(); await failed;
    assert.equal(f.messages.length, before, 'late cleanup cannot report an old failure over the replacement room');
  }
  {
    const f = fixture();
    const joined = f.bridge.connect('wss://test', 'token', null, false, 101);
    await settle();
    const room = f.rooms[0];
    room.join.resolve(); await joined;
    const stream = media(f, room, 'sender');
    const calls = [];
    const pub = { kind: 'video', source: 'screen_share', setSubscribed(on) { calls.push(on); } };
    room.remoteParticipants.set('sender#video', { identity: 'sender#video', trackPublications: new Map([['screen', pub]]) });
    f.timers.findLast(t => t.ms === 12000).fn();
    assert.deepEqual(calls, [false], 'a subscribed track without a decoded first frame must recover');
    f.timers.findLast(t => t.ms === 300).fn();
    assert.deepEqual(calls, [false, true], 'resubscribe without touching the publisher');
    stream.video.elements.at(-1).dispatch('loadeddata');
    f.advance(21000);
    f.timers.findLast(t => t.ms === 12000).fn();
    assert.deepEqual(calls, [false, true], 'a decoded frame cancels recovery');
  }
  {
    const f = fixture();
    const joined = f.bridge.connect('wss://test', 'token', null, false, 102);
    await settle(); f.rooms[0].join.resolve(); await joined;
    media(f, f.rooms[0], 'sender');
    const timer = f.timers.findLast(t => t.ms === 12000);
    const before = f.messages.length;
    f.bridge.setViewerVisibility(false);
    timer.fn();
    assert.equal(f.messages.length, before, 'a hidden viewer must not reconnect');
    f.bridge.setViewerVisibility(true);
    f.bridge.detach('screenshare-viewer-sender');
    const afterDetach = f.messages.length;
    timer.fn();
    assert.equal(f.messages.length, afterDetach, 'a detached tile must not reconnect');
  }
  {
    const f = fixture();
    const joined = f.bridge.connect('wss://test', 'token', null, false, 104);
    await settle(); const room = f.rooms[0]; room.join.resolve(); await joined;
    media(f, room, 'sender');
    const calls = [];
    const pub = { kind: 'video', source: 'screen_share', setSubscribed(on) { calls.push(on); } };
    room.remoteParticipants.set('sender#video', { identity: 'sender#video', trackPublications: new Map([['screen', pub]]) });
    for (let attempt = 0; attempt < 3; attempt++) {
      f.advance(21000);
      f.timers.findLast(t => t.ms === 12000).fn();
      f.timers.findLast(t => t.ms === 300).fn();
    }
    assert.deepEqual(calls, [false, true, false, true, false, true]);
    f.advance(21000);
    f.timers.findLast(t => t.ms === 12000).fn();
    assert.equal(calls.length, 6, 'subscription retries must be bounded');
    assert.equal(f.messages.at(-1).status, 'retry', 'escalate to the video-room lifecycle');
    assert.equal(f.messages.at(-1).generation, 104);
    assert.equal(f.messages.some(m => m.__dxf === 'screen-share-ended'), false);
  }
  for (const publishing of [false, true]) {
    const f = fixture();
    const joined = f.bridge.connect('wss://test', 'token', null, false, 103);
    await settle(); const room = f.rooms[0]; room.join.resolve(); await joined;
    room.emit('ConnectionStateChanged', 'reconnecting');
    const timer = f.timers.findLast(t => t.ms === 12000);
    room.emit('ConnectionStateChanged', 'connected');
    const before = f.messages.length;
    timer.fn();
    assert.equal(f.messages.length, before, 'a completed SDK reconnect cancels the timeout');
    f.bridge.testSetBrowserCapture(publishing);
    room.emit('ConnectionStateChanged', 'reconnecting');
    f.timers.findLast(t => t.ms === 12000).fn();
    assert.equal(f.messages.at(-1).status, publishing ? 'connected' : 'retry', 'subscriber recovery must preserve a browser publisher');
  }
  for (const explicitLeave of [false, true]) {
    const f = fixture();
    const a = f.bridge.connect('wss://a', 'a-token', null, false, 20);
    await settle();
    f.rooms[0].join.resolve();
    await a;
    const old = media(f, f.rooms[0], 'old');
    f.rooms[0].leave = deferred();
    const b = explicitLeave ? f.bridge.disconnect() : f.bridge.connect('wss://b', 'b-token', null, false, 21);
    await settle();
    assert.equal(f.rooms[0].disconnects, 1);
    const c = f.bridge.connect('wss://c', 'c-token', null, false, 22);
    await settle();
    f.rooms[1].join.resolve();
    await c;
    assert.equal('old|screen' in f.bridge.testTracks, false, 'A tracks must be cleared even when B is superseded during teardown');
    assert.equal('old' in f.bridge.testAudioTracks, false);
    assert.equal(old.container.children.length, 0);
    assert.equal(old.video.detached.length, 1);
    assert.equal(old.audio.detached.length, 1);
    assert.equal(old.audio.elements[0].removed, true);
    const active = media(f, f.rooms[1], 'active');
    f.rooms[0].leave.resolve();
    await b;
    assert.equal(f.bridge.testTracks['active|screen'], active.video);
    assert.equal(f.bridge.testAudioTracks.active, active.audio);
    assert.equal(active.container.children.length, 1);
    assert.equal(active.video.detached.length, 0);
    assert.equal(active.audio.detached.length, 0);
    assert.equal(active.audio.elements[0].removed, undefined);
    assert.equal(f.rooms.length, 2, 'the superseded B connection must not join');
  }
  console.log('Overlapping room changes clear old video/audio before teardown and preserve replacement media.');
  {
    const f = fixture();
    const pending = f.bridge.connect('wss://test', 'token', null, false, 1);
    await settle();
    f.rooms[0].join.reject(new Error('network offline'));
    await pending;
    const state = f.messages.findLast(m => m.__dxf === 'screen-room-state');
    assert.equal(state.generation, 1);
    assert.equal(state.status, 'retry');
    assert.equal(f.rooms.length, 1);
    assert.equal(f.timers.length, 0, 'JavaScript must not schedule reconnects');
    const retry = f.bridge.connect('wss://test', 'token', null, false, 2);
    await settle();
    f.rooms[1].join.resolve();
    await retry;
    assert.equal(f.messages.at(-1).status, 'connected');
    assert.equal(f.messages.at(-1).generation, 2);
    f.rooms[0].emit('Disconnected', 'old failure');
    assert.equal(f.messages.at(-1).status, 'connected');
  }
  {
    const f = fixture();
    const pending = f.bridge.connect('wss://old', 'old-token', null, false, 3);
    await settle();
    await f.bridge.disconnect();
    const count = f.messages.length;
    f.rooms[0].join.resolve();
    await pending;
    assert.equal(f.messages.length, count, 'a join completed after leaving must remain silent');
    assert.ok(f.rooms[0].disconnects >= 1);
  }
  {
    const f = fixture();
    const old = f.bridge.connect('wss://old', 'old-token', null, false, 4);
    await settle();
    const next = f.bridge.connect('wss://next', 'next-token', null, false, 5);
    await settle();
    f.rooms[0].join.resolve();
    await old;
    assert.equal(f.messages.some(m => m.status === 'connected' && m.generation === 4), false);
    f.rooms[1].join.resolve();
    await next;
    assert.equal(f.messages.at(-1).generation, 5);
    assert.equal(f.messages.at(-1).status, 'connected');
  }
  {
    const f = fixture();
    const old = f.bridge.connect('wss://old', 'old-token', null, false, 6);
    await settle();
    f.rooms[0].join.resolve();
    await old;
    f.rooms[0].leave = deferred();
    const leaving = f.bridge.disconnect();
    await settle();
    const next = f.bridge.connect('wss://next', 'next-token', null, false, 7);
    await settle();
    f.rooms[1].join.resolve();
    await next;
    f.rooms[0].leave.resolve();
    await leaving;
    f.rooms[1].emit('Disconnected', 'network interrupted');
    assert.equal(f.messages.at(-1).generation, 7);
    assert.equal(f.messages.at(-1).status, 'retry', 'old teardown must not clear the new room');
  }
  {
    const f = fixture({ constructorFailure: true });
    await f.bridge.connect('wss://test', 'token', null, false, 9);
    assert.equal(f.messages.at(-1).status, 'retry');
    assert.equal(f.messages.at(-1).generation, 9);
    assert.equal(f.timers.length, 0);
  }
  {
    const f = fixture({ encrypted: true });
    const pending = f.bridge.connect('wss://test', 'token', 'secret', true, 10);
    await settle();
    f.rooms[0].keySetup.reject(new Error('encryption failed'));
    await pending;
    assert.equal(f.messages.at(-1).status, 'blocked');
    assert.equal(f.rooms[0].disconnects, 1);
    assert.equal(f.workers[0].terminated, true);
  }
  {
    const f = fixture({ encrypted: true });
    const old = f.bridge.connect('wss://old', 'old-token', 'old-key', true, 11);
    await settle();
    f.rooms[0].leave = deferred();
    f.rooms[0].keySetup.reject(new Error('old encryption failed'));
    await settle();
    const next = f.bridge.connect('wss://next', 'next-token', 'new-key', true, 12);
    await settle();
    f.rooms[0].leave.resolve();
    await old;
    assert.notEqual(f.workers[1].terminated, true, 'old failure must preserve the new encryption worker');
    assert.equal(f.messages.some(m => m.__dxf === 'e2ee-error'), false);
    f.rooms[1].keySetup.resolve();
    await settle();
    f.rooms[1].join.resolve();
    await next;
    assert.equal(f.messages.at(-1).status, 'connected');
    assert.equal(f.messages.at(-1).generation, 12);
  }
  {
    const f = fixture();
    await f.bridge.connect('wss://test', 'token', 'secret', true, 8);
    assert.equal(f.rooms.length, 0, 'missing encryption support must never join in the clear');
    assert.equal(f.messages.at(-1).generation, 8);
    assert.equal(f.messages.at(-1).status, 'blocked');
    assert.equal(f.timers.length, 0);
  }
  {
    const f = fixture({ encrypted: true });
    const pending = f.bridge.connect('wss://test', 'token', null, true, 13);
    await settle();
    assert.equal(f.rooms[0].e2eeEnabled, undefined, 'a room must not be joined with encryption off while the key is missing');
    assert.equal(f.rooms[0].joined, undefined);
    assert.equal(f.messages.some(m => m.__dxf === 'e2ee-error'), false, 'waiting for the key is not a failure');
    f.bridge.setE2eeKey('secret');
    await settle();
    assert.equal(f.rooms[0].e2eeEnabled, true, 'the room enables encryption once the key arrives');
    f.rooms[0].keySetup.resolve();
    f.rooms[0].join.resolve();
    await pending;
    assert.equal(f.rooms[0].joined, true);
    assert.equal(f.messages.at(-1).status, 'connected');
    assert.equal(f.messages.at(-1).generation, 13);
  }
  {
    const f = fixture({ encrypted: true });
    const pending = f.bridge.connect('wss://test', 'token', null, true, 14);
    await settle();
    const wait = f.timers.find(t => t.ms === 10000);
    assert.ok(wait, 'joining must wait a bounded time for the key');
    wait.fn();
    await pending;
    const error = f.messages.findLast(m => m.__dxf === 'e2ee-error');
    assert.ok(error && /key did not arrive/.test(error.detail), 'an absent key must be reported instead of joined around');
    assert.equal(f.messages.at(-1).status, 'retry');
    assert.equal(f.rooms[0].joined, undefined);
    assert.equal(f.rooms[0].e2eeEnabled, undefined);
    assert.equal(f.rooms[0].disconnects, 1);
    assert.equal(f.workers[0].terminated, true);
  }
  {
    const f = fixture({ encrypted: true });
    const old = f.bridge.connect('wss://old', 'old-token', null, true, 15);
    await settle();
    const wait = f.timers.find(t => t.ms === 10000);
    const next = f.bridge.connect('wss://next', 'next-token', null, false, 16);
    await settle();
    f.rooms[1].join.resolve();
    await next;
    wait.fn();
    await old;
    media(f, f.rooms[1], 'replacement');
    assert.equal(f.messages.some(m => m.__dxf === 'e2ee-error'), false,
      'an expired key wait must not report an error for a replacement room');
  }
  {
    const f = fixture({ encrypted: true });
    const join = f.bridge.connect('wss://test', 'token', null, true, 17);
    await settle();
    const track = { stop() { this.stopped = true; }, addEventListener() {}, getSettings() { return {}; } };
    const stream = { getVideoTracks() { return [track]; }, getTracks() { return [track]; } };
    f.devices.getUserMedia = async () => stream;
    const camera = f.bridge.startCamera({});
    await settle();
    await f.bridge.stopCamera();
    f.bridge.setE2eeKey('secret');
    await settle();
    f.rooms[0].keySetup.resolve();
    f.rooms[0].join.resolve();
    await Promise.all([join, camera]);
    assert.equal(track.stopped, true);
    assert.equal(f.rooms[0].localParticipant.published.length, 0,
      'stopping a camera during the key wait must prevent publication');
    assert.equal(f.messages.some(m => m.__dxf === 'camera-started'), false);
  }
  console.log('Native video lifecycle bridge: retry reporting, cancellation, room replacement and encryption guards passed.');
})().catch(error => { console.error(error); process.exitCode = 1; });
