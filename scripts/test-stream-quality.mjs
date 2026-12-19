import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import vm from 'node:vm';

const source = readFileSync(new URL('../client/src/features/screenshare.rs', import.meta.url), 'utf8');
const bridge = source.split('const SCREEN_JS: &str = r#"')[1].split('"#;')[0];
new vm.Script(bridge);
const start = bridge.indexOf('  function screenQualityReason(');
const end = bridge.indexOf('  async function startShare(', start);
assert.ok(start >= 0 && end > start, 'screen quality helpers must be present');
let now = 1000;
let incoming = { width: 1280, height: 720, fps: 30 };
const reports = new Map();
const screenPubs = new Map();
const policy = new Map();
const participants = new Map();
const healthReports = new Map();
const screenTrack = { sid: 'screen' };
const context = vm.createContext({
  qualityReports: reports,
  screenPubs,
  screenParticipants: participants,
  qualityPolicy: policy,
  healthReports,
  screenWanted: () => true,
  screenRecoveries: new Map(),
  connectionRequest: {},
  viewerVisible: true,
  selfPreviewIdentity: 'self',
  attached: {},
  LK: () => ({ VideoQuality: { LOW: 0, MEDIUM: 1, HIGH: 2 },
    ConnectionQuality: { Poor: 'poor', Excellent: 'excellent' } }),
  console: { warn: () => {}, error: () => {}, log: () => {} },
  Date: { now: () => now },
  videoTrackFor: () => screenTrack,
  videoStatsReport: async () => new Map([['video', {
    type: 'inbound-rtp', kind: 'video', frameWidth: incoming.width,
    frameHeight: incoming.height, framesPerSecond: incoming.fps,
  }]]),
});
vm.runInContext(bridge.slice(start, end), context);
const full = { width: 2560, height: 1440, primaryWidth: 2560, primaryHeight: 1440,
  captureFps: 60, primaryFps: 60, adaptive: true, bandwidth: false };

test('first-frame quality recovery respects receiver backoff and the matching publication', () => {
  policy.clear();
  participants.clear();
  screenPubs.clear();
  const calls = [];
  screenPubs.set('screen', { setVideoQuality: quality => calls.push(quality) });
  context.requestInitialQuality('viewer', screenTrack);
  assert.deepEqual(calls, [2]);
  calls.length = 0;
  for (const hold of [{ probeAt: now + 30000 }, { probingSince: now }]) {
    policy.set('screen', hold);
    context.requestInitialQuality('viewer', screenTrack);
  }
  policy.clear();
  participants.set('screen', { connectionQuality: 'poor' });
  context.requestInitialQuality('viewer', screenTrack);
  participants.clear();
  context.requestInitialQuality('self', screenTrack);
  context.requestInitialQuality('viewer', { sid: 'replaced' });
  assert.deepEqual(calls, []);
  screenPubs.clear();
});

test('lower layer indicates receiver connection adaptation', () => {
  assert.equal(context.screenQualityReason(full, incoming), 'receiver');
  assert.equal(context.screenQualityReason(full, { width: 2560, height: 1440 }), '');
  assert.equal(context.screenQualityReason({ ...full, primaryWidth: 0, primaryHeight: 0 }, incoming), 'receiver');
});
test('sender bandwidth limitation is distinguished from CPU and lower source resolution', () => {
  const limited = { ...full, primaryWidth: 1280, primaryHeight: 720 };
  assert.equal(context.screenQualityReason({ ...limited, bandwidth: true }, incoming), 'sender');
  assert.equal(context.screenQualityReason(limited, incoming), '');
  assert.equal(context.screenQualityReason({ ...full, width: 2560, height: 1440 }, { width: 2560, height: 1440 }), '');
  assert.equal(context.screenQualityReason({ ...full, adaptive: false }, incoming), '');
});
test('frame rate loss only labels sender when bandwidth is the reported cause', () => {
  const slow = { ...full, primaryFps: 30 };
  assert.equal(context.screenQualityReason({ ...slow, bandwidth: true }, { width: 2560, height: 1440 }), 'sender');
  assert.equal(context.screenQualityReason(slow, { width: 2560, height: 1440 }), '');
});
test('notice waits for sustained reduction, clears on recovery and expires without status', async () => {
  reports.set('screen', { status: full, at: now, reason: '', since: now });
  assert.equal((await context.previewStats('viewer')).qualityReason, undefined);
  now += 4001;
  assert.equal((await context.previewStats('viewer')).qualityReason, 'receiver');
  incoming = { width: 2560, height: 1440, fps: 60 };
  assert.equal((await context.previewStats('viewer')).qualityReason, undefined);
  incoming = { width: 1280, height: 720, fps: 30 };
  now += 11000;
  assert.equal((await context.previewStats('viewer')).qualityReason, undefined);
});

test('receiver limitation pins the stable layer and only probes High after a backed-off wait', async () => {
  reports.clear();
  screenPubs.clear();
  policy.clear();
  participants.clear();
  const calls = [];
  screenPubs.set('screen', { setVideoQuality: (quality) => calls.push(quality) });

  const reduced = { width: 1280, height: 720, fps: 30 };
  const primary = { width: 2560, height: 1440, fps: 60 };
  const receiver = (since) => reports.set('screen', { status: full, at: now, reason: 'receiver', since });
  const recovered = (since) => reports.set('screen', { status: full, at: now, reason: '', since });

  incoming = reduced;
  receiver(now);
  await context.previewStats('viewer');
  assert.equal(calls.length, 0, 'not until the reduction is sustained');

  now += 3000;
  receiver(now - 3000);
  await context.previewStats('viewer');
  assert.deepEqual(calls, [1], 'pins the stable lower layer, never High');

  calls.length = 0;
  now += 10000;
  receiver(now - 10000);
  await context.previewStats('viewer');
  assert.deepEqual(calls, [], 'polling must not re-pin Medium or postpone the probe');

  calls.length = 0;
  receiver(now - 10000);
  await context.previewStats('viewer');
  assert.equal(calls.length, 0, 'no probe before the hold');
  now += 20001;
  receiver(now - 30001);
  await context.previewStats('viewer');
  assert.deepEqual(calls, [2], 'probes High while still receiving 720p after the original hold');

  calls.length = 0;
  incoming = reduced;
  now += 3000;
  receiver(now - 3000);
  await context.previewStats('viewer');
  assert.deepEqual(calls, [], 'allow time for the requested High layer to arrive');
  now += 9001;
  receiver(now - 12001);
  await context.previewStats('viewer');
  assert.deepEqual(calls, [1], 're-pins Medium after a failed probe');

  calls.length = 0;
  receiver(now - 12001);
  await context.previewStats('viewer');
  assert.equal(calls.length, 0, 'no probe yet');
  now += 30001;
  receiver(now - 42002);
  await context.previewStats('viewer');
  assert.equal(calls.length, 0, 'still inside the doubled hold');
  now += 30000;
  receiver(now - 72002);
  await context.previewStats('viewer');
  assert.deepEqual(calls, [2], 'probes again after the doubled hold');
  incoming = primary;
  now += 1000;
  recovered(now);
  await context.previewStats('viewer');
  now += 12001;
  recovered(now - 12001);
  await context.previewStats('viewer');
  assert.equal(policy.get('screen').fails, 0, 'successful recovery clears the backoff');
  assert.equal(policy.get('screen').probeAt, 0);
});

test('a Poor participant blocks the High probe until its connection recovers', async () => {
  reports.clear();
  screenPubs.clear();
  policy.clear();
  participants.clear();
  const calls = [];
  screenPubs.set('screen', { setVideoQuality: (quality) => calls.push(quality) });
  const reduced = { width: 1280, height: 720, fps: 30 };

  incoming = reduced;
  reports.set('screen', { status: full, at: now, reason: 'receiver', since: now - 3000 });
  await context.previewStats('viewer');
  assert.deepEqual(calls, [1], 'pins Medium first');

  calls.length = 0;
  incoming = reduced;
  participants.set('screen', { connectionQuality: 'poor' });
  reports.set('screen', { status: full, at: now, reason: 'receiver', since: now - 3000 });
  now += 30001;
  reports.get('screen').at = now;
  await context.previewStats('viewer');
  assert.equal(calls.length, 0, 'no probe while the participant is Poor');

  participants.set('screen', { connectionQuality: 'excellent' });
  now += 1000;
  reports.get('screen').at = now;
  await context.previewStats('viewer');
  assert.deepEqual(calls, [2], 'probes High once the connection is not Poor');
});

test('a stale or missing publisher report cannot permanently pin the receiver to Medium', async () => {
  for (const missing of [false, true]) {
    reports.clear(); policy.clear(); screenPubs.clear(); participants.clear();
    const calls = [];
    screenPubs.set('screen', { setVideoQuality: quality => calls.push(quality) });
    incoming = { width: 1280, height: 720, fps: 30 };
    now += 50000;
    reports.set('screen', { status: full, at: now, reason: 'receiver', since: now - 3000 });
    await context.previewStats('viewer');
    assert.deepEqual(calls, [1]);
    if (missing) reports.clear();
    now += 30001;
    await context.previewStats('viewer');
    assert.deepEqual(calls, [1, 2], 'probe High even without fresh publisher metadata');
    await context.previewStats('viewer');
    assert.deepEqual(calls, [1, 2], 'do not flood repeat quality requests');
  }
});

test('quality reports must belong to the sending participant and preserve the warning timer', () => {
  let handler;
  const room = { on: (event, callback) => { handler = callback; } };
  const dataContext = vm.createContext({ room, thisRoom: room,
    lk: { RoomEvent: { DataReceived: 'data' } }, TextDecoder, qualityReports: reports,
    Date: { now: () => now },
  });
  const start = bridge.indexOf('    thisRoom.on(lk.RoomEvent.DataReceived,');
  const end = bridge.indexOf('    thisRoom.on(lk.RoomEvent.EncryptionError,', start);
  vm.runInContext(bridge.slice(start, end), dataContext);
  reports.clear();
  const sender = { trackPublications: new Map([['screen', {}]]) };
  const packet = new TextEncoder().encode(JSON.stringify({ ...full, sid: 'screen' }));
  handler(packet, { trackPublications: new Map() }, null, 'gromi.screen-quality.v1');
  assert.equal(reports.size, 0);
  handler(packet, sender, null, 'unrelated');
  assert.equal(reports.size, 0);
  handler(packet, sender, null, 'gromi.screen-quality.v1');
  assert.equal(reports.size, 1);
  handler(new TextEncoder().encode(JSON.stringify({ ...full, sid: 'screen', cpu: 'true' })), sender, null, 'gromi.screen-quality.v1');
  assert.equal(reports.get('screen').status.cpu, undefined, 'malformed optional health fields cannot replace a valid report');
  reports.get('screen').reason = 'receiver';
  const since = reports.get('screen').since;
  now += 3000;
  handler(packet, sender, null, 'gromi.screen-quality.v1');
  assert.equal(reports.get('screen').since, since);
  assert.equal(reports.get('screen').reason, 'receiver');
  now += 11000;
  handler(packet, sender, null, 'gromi.screen-quality.v1');
  assert.equal(reports.get('screen').reason, '');
  assert.equal(reports.get('screen').since, now);
  assert.equal(reports.get('screen').at, now);
});

test('hidden viewers pause video while only inline-watched screens subscribe', () => {
  const subscribed = new Map();
  const participant = (identity, source) => ({ identity,
    trackPublications: new Map([[identity, { kind: 'video', source,
      setSubscribed: (enabled) => subscribed.set(identity, enabled) }]]),
  });
  const room = { remoteParticipants: new Map([
    ['other', participant('other', 'screen')], ['detached', participant('detached', 'screen')],
    ['self', participant('self', 'screen')], ['camera', participant('camera', 'camera')],
  ]) };
  const visibilityContext = vm.createContext({ room, window: {}, selfPreviewIdentity: 'self',
    healthReports,
    refreshAudioWatches: () => {},
    selfPreviewEnabled: false, applySelfPreviewSubscription: () => {},
    baseIdentity: (identity) => identity, kindOf: (pub) => pub.source,
  });
  const start = bridge.indexOf('  let viewerTargets = null;');
  const end = bridge.indexOf('  let nativeStreamAudio', start);
  vm.runInContext(bridge.slice(start, end), visibilityContext);
  visibilityContext.setDetachedScreens(['detached']);
  visibilityContext.setInlineScreens(['other']);
  visibilityContext.setViewerVisibility(false);
  assert([...subscribed.values()].every((value) => !value));
  visibilityContext.setViewerVisibility(true);
  assert.equal(subscribed.get('other'), true, 'an inline-watched screen subscribes');
  assert.equal(subscribed.get('camera'), true);
  assert.equal(subscribed.get('detached'), false, 'the detached viewer owns that screen');
  assert.ok(!subscribed.get('self'), 'the self preview is not the plain subscription');
  visibilityContext.setMediaPanelVisibility(false);
  assert.equal(subscribed.get('other'), false, 'leaving the guild chat pauses its screen');
  assert.equal(subscribed.get('camera'), false, 'hidden camera previews stop receiving video');
  assert.equal(visibilityContext.window.__dxMediaPanelVisible, false);
  visibilityContext.setMediaPanelVisibility(true);
  assert.equal(subscribed.get('other'), true);
  assert.equal(subscribed.get('camera'), true);

  subscribed.clear();
  visibilityContext.setInlineScreens([]);
  assert.equal(subscribed.get('other'), false, 'a screen nobody watches stays paused');

  visibilityContext.setViewerTargets(['other']);
  assert.equal(subscribed.get('camera'), false);
  visibilityContext.setViewerTargets(null);
  assert.equal(subscribed.get('camera'), true);
  subscribed.set('camera', false);
  visibilityContext.setDetachedScreens([]);
  assert.equal(subscribed.get('camera'), false, 'docking a screen preserves camera subscriptions');
});

test('camera requests follow their largest rendered view without lowering screen quality', () => {
  let requested;
  const camera = { sid: 'camera' };
  const room = { remoteParticipants: new Map([['person', {
    trackPublications: new Map([['camera', { trackSid: 'camera', setVideoDimensions: (dimensions) => { requested = dimensions; } }],
      ['screen', { trackSid: 'screen', setVideoDimensions: () => assert.fail('screen must request full quality') }]]),
  }]]) };
  const attached = {
    small: { kind: 'camera', track: camera, el: { getBoundingClientRect: () => ({ width: 160, height: 90 }) } },
    large: { kind: 'camera', track: camera, el: { getBoundingClientRect: () => ({ width: 640, height: 360 }) } },
  };
  const cameraContext = vm.createContext({ room, attached, window: { devicePixelRatio: 1 } });
  const start = bridge.indexOf('  function requestCameraDimensions(');
  const end = bridge.indexOf('  function attachInto(', start);
  vm.runInContext(bridge.slice(start, end), cameraContext);
  cameraContext.requestCameraDimensions(camera);
  assert.equal(requested.width, 640);
  assert.equal(requested.height, 360);
});

function healthSequence(status = full) {
  healthReports.clear();
  const key = {};
  let sample = { id: 'inbound', timestamp: 0, frameWidth: 2560, frameHeight: 1440,
    framesPerSecond: 60, packetsReceived: 0, packetsLost: 0, framesDecoded: 0,
    framesDropped: 0, totalDecodeTime: 0, freezeCount: 0, totalFreezesDuration: 0 };
  context.inboundHealth(key, sample, status, 0);
  return (changes = {}, report = status) => {
    sample = { ...sample, timestamp: sample.timestamp + 1000,
      packetsReceived: sample.packetsReceived + 1000,
      framesDecoded: sample.framesDecoded + 60,
      totalDecodeTime: sample.totalDecodeTime + 0.06, ...changes };
    return context.inboundHealth(key, sample, report, sample.timestamp);
  };
}

test('56 FPS, high jitter, low bitrate and an isolated lost packet do not blame the network', () => {
  const tick = healthSequence();
  for (let i = 0; i < 12; i++) assert.equal(tick({ framesPerSecond: 56, jitter: 0.15, packetsLost: 1, bytesReceived: 3000 }), '');
});

test('sustained loss with interrupted playback warns, then requires stable recovery', () => {
  const tick = healthSequence();
  for (let i = 1; i <= 3; i++) assert.equal(tick({ packetsLost: i * 60, framesPerSecond: 30 }), '');
  assert.equal(tick({ packetsLost: 240, framesPerSecond: 30 }), 'receiver-network');
  for (let i = 0; i < 3; i++) assert.equal(tick({ framesPerSecond: 60 }), 'receiver-network');
  assert.equal(tick({ framesPerSecond: 60 }), '');
});

test('decoder attribution needs processing cost, playback symptoms and measured low loss', () => {
  const tick = healthSequence();
  let result;
  for (let i = 1; i <= 5; i++) result = tick({ framesPerSecond: 30, totalDecodeTime: i * 1.2 });
  assert.equal(result, 'receiver-device');
  const unknown = healthSequence();
  for (let i = 1; i <= 5; i++) result = unknown({ framesPerSecond: 30, totalDecodeTime: i * 1.2, packetsLost: undefined });
  assert.equal(result, '', 'missing loss counters are not proof of a healthy network');
});

test('simulcast at 720p/30 does not count as a 1440p/60 playback failure', () => {
  const tick = healthSequence();
  for (let i = 1; i <= 6; i++) assert.equal(tick({ frameWidth: 1280, frameHeight: 720,
    framesPerSecond: 30, totalDecodeTime: i * 1.5 }), '');
});

test('one FPS with incoming video data warns without inventing a decoder or network cause', () => {
  const tick = healthSequence(full);
  let result;
  for (let i = 1; i <= 6; i++) result = tick({ framesDecoded: i,
    framesPerSecond: 1, totalDecodeTime: i * 0.001 });
  assert.equal(result, 'receiver-output');
});

test('display drops with healthy decoding and low loss identify the receiving device', () => {
  const tick = healthSequence();
  let result;
  for (let i = 1; i <= 6; i++) result = tick({ playbackId: 'visible-video', renderFrames: i * 60, renderDropped: i * 10 });
  assert.equal(result, 'receiver-device');
  assert.equal(tick({ playbackId: undefined, renderFrames: undefined, renderDropped: undefined }), '');
});

test('low bitrate remains measurable without masking receiver playback failures', () => {
  const tick = healthSequence({ ...full, lowBitrate: true });
  let result;
  for (let i = 1; i <= 6; i++) result = tick({ playbackId: 'visible-video', renderFrames: i * 60, renderDropped: i * 10 });
  assert.equal(result, 'receiver-device');
  const healthy = healthSequence({ ...full, lowBitrate: true });
  for (let i = 1; i <= 6; i++) result = healthy();
  assert.equal(result, 'sender-bitrate');
});

test('brief gaps during smooth 1440p playback do not raise a warning', () => {
  const tick = healthSequence();
  for (let i = 1; i <= 8; i++) {
    assert.equal(tick({ framesPerSecond: 36, framesDecoded: i * 36,
      freezeCount: i, totalFreezesDuration: i * 0.08 }), '');
  }
});

test('without duration use presented frames then decoded frames', () => {
  const tick = healthSequence();
  let result;
  for (let i = 1; i <= 12; i++) {
    result = tick({ freezeCount: i, framesDecoded: i * 36, totalFreezesDuration: undefined,
      renderFrames: i > 5 ? i * 8 : undefined });
    if (i <= 5) assert.equal(result, '');
  }
  assert.equal(result, 'unstable');
});

test('repeated freezes without attribution get a generic warning; static content does not', () => {
  const tick = healthSequence();
  let result;
  for (let i = 1; i <= 5; i++) result = tick({ freezeCount: i, totalFreezesDuration: i * 0.25 });
  assert.equal(result, 'unstable');
  const still = healthSequence();
  for (let i = 1; i <= 6; i++) assert.equal(still({ framesPerSecond: 1, framesDecoded: i, packetsReceived: i * 2 }), '');
});

test('fresh sender reports distinguish connection and device limitations', () => {
  for (const [status, expected] of [[{ ...full, bandwidth: true }, 'sender-network'],
    [{ ...full, cpu: true }, 'sender-encoder'], [{ ...full, captureLimited: true }, 'sender-device'],
    [{ ...full, captureLimited: true, captureSlow: true }, 'sender-capture'],
    [{ ...full, captureLimited: true, captureSlow: false }, 'sender-encoder'],
    [{ ...full, outputSlow: true }, 'sender-output'],
    [{ ...full, lowBitrate: true }, 'sender-bitrate'],
    [{ ...full, lowBitrate: true, voiceLimited: true, bandwidth: true }, 'sender-voice']]) {
    const tick = healthSequence(status);
    let result;
    for (let i = 0; i < 5; i++) result = tick();
    assert.equal(result, expected);
    for (let i = 0; i < 4; i++) result = tick({}, null);
    assert.equal(result, '', 'expired metadata cannot keep attributing a sender limitation');
  }
});

test('local sender notices debounce, recover, and reset across sessions', async () => {
  healthReports.clear();
  const limited = { id: 'share-1', cpu: true };
  now = 0;
  assert.equal(await context.senderHealth(limited), '');
  now = 4000;
  assert.equal(await context.senderHealth(limited), '', 'a polling gap restarts observation');
  for (now = 5000; now <= 8000; now += 1000) await context.senderHealth(limited);
  assert.equal(await context.senderHealth(limited), 'local-encoder');
  assert.equal(await context.senderHealth({ id: 'share-2', bandwidth: true }), '');
  assert.equal(await context.senderHealth({ active: false }), '');
  assert.equal(healthReports.size, 0);
});

test('native sender notices identify capture, encoding and low output, then clear on recovery', async () => {
  for (const [flags, expected] of [
    [{ captureSlow: true, captureLimited: true }, 'local-capture'],
    [{ captureSlow: false, captureLimited: true }, 'local-encoder'],
    [{ outputSlow: true }, 'local-output'],
    [{ bandwidth: true, captureSlow: true }, 'local-network'],
    [{ lowBitrate: true }, 'local-bitrate'],
    [{ lowBitrate: true, voiceLimited: true, bandwidth: true }, 'local-voice'],
  ]) {
    healthReports.clear();
    let result;
    for (let second = 0; second <= 5; second++) {
      now = second * 1000;
      result = await context.senderHealth({ id: 'native', ...flags });
    }
    assert.equal(result, expected);
    for (let second = 6; second <= 10; second++) {
      now = second * 1000;
      result = await context.senderHealth({ id: 'native' });
    }
    assert.equal(result, '');
  }
});

test('startup warning waits for playable video and clears when the first frame arrives', async () => {
  const previousViews = context.attached;
  const previousTrack = context.videoTrackFor;
  try {
    const view = { identity: 'pending', kind: 'screen', firstFrame: false, waitingSince: 0 };
    context.attached = { pending: view };
    context.videoTrackFor = () => null;
    now = 11999;
    assert.equal(await context.previewStats('pending'), null);
    now = 12000;
    assert.equal((await context.previewStats('pending')).healthReason, 'waiting-video');
    assert.equal(await context.previewStats('another'), null);
    view.firstFrame = true;
    assert.equal(await context.previewStats('pending'), null);
    delete context.attached.pending;
    assert.equal(await context.previewStats('pending'), null);
  } finally {
    context.attached = previousViews;
    context.videoTrackFor = previousTrack;
  }
});

test('failed stats preserve startup warnings without inventing an empty sample', async () => {
  const previousViews = context.attached;
  const previousReport = context.videoStatsReport;
  try {
    context.attached = { pending: { identity: 'pending', kind: 'screen', firstFrame: false, waitingSince: 0 } };
    context.videoStatsReport = async () => { throw new Error('stats unavailable'); };
    now = 11999;
    assert.equal(await context.previewStats('pending'), null);
    now = 12000;
    assert.equal((await context.previewStats('pending')).healthReason, 'waiting-video');
    assert.equal(await context.previewStats('another'), null);
    context.attached.pending.firstFrame = true;
    assert.equal(await context.previewStats('pending'), null);
  } finally {
    context.attached = previousViews;
    context.videoStatsReport = previousReport;
  }
});

test('track replacement, counter reset and a hidden interval cannot inherit a playback warning', () => {
  const tick = healthSequence();
  for (let i = 1; i <= 4; i++) tick({ freezeCount: i, totalFreezesDuration: i * 0.25 });
  assert.equal(tick({ freezeCount: 5, totalFreezesDuration: 1.25 }), 'unstable');
  assert.equal(tick({ id: 'replacement', timestamp: 0, freezeCount: 0 }), '');
  const reset = healthSequence();
  for (let i = 1; i <= 4; i++) reset({ freezeCount: i, totalFreezesDuration: i * 0.25 });
  assert.equal(reset({ freezeCount: 5, totalFreezesDuration: 1.25 }), 'unstable');
  assert.equal(reset({ framesDecoded: 0, freezeCount: 0 }), '', 'counter rollback begins a fresh observation');
  const key = {};
  context.inboundHealth(key, { id: 'track', timestamp: 1000 }, full, 1000);
  const state = healthReports.get(key);
  state.shown = 'receiver-network';
  assert.equal(context.inboundHealth(key, { id: 'track', timestamp: 5000 }, full, 5000), '');
});

test('browser sender shares authenticated track status without enabling Diagnostics and ignores a replaced room', async () => {
  const sent = [];
  const localTrack = { sid: 'local-screen' };
  const localRoom = { localParticipant: { publishData: async (bytes, options) => sent.push({ status: JSON.parse(new TextDecoder().decode(bytes)), options }) } };
  const senderContext = vm.createContext({ healthReports: new Map(), localShareVideoTrack: localTrack,
    shareBitrateBudget: 12000000,
    room: localRoom, screenCaptureTrack: { getSettings: () => ({ width: 1920, height: 1080, frameRate: 60 }) },
    videoStatsReport: async () => new Map([['out', { type: 'outbound-rtp', kind: 'video',
      frameWidth: 1920, frameHeight: 1080, framesPerSecond: 30, qualityLimitationReason: 'cpu' }]]),
    statsSampleKey: () => 'local-sample', Date: { now: () => now }, TextEncoder, console });
  vm.runInContext(bridge.slice(start, end), senderContext);
  now = 1000;
  assert.equal(await senderContext.senderHealth(null), '');
  assert.equal(sent.length, 1);
  assert.equal(sent[0].status.cpu, true);
  assert.equal(sent[0].status.sid, localTrack.sid);
  assert.equal(sent[0].options.topic, 'gromi.screen-quality.v1');
  now = 2000;
  await senderContext.senderHealth(null);
  assert.equal(sent.length, 1, 'status reports are paced independently of the polling frequency');
  now = 4000;
  await senderContext.senderHealth(null);
  assert.equal(sent.length, 2);
  senderContext.videoStatsReport = async () => { senderContext.room = {}; return new Map(); };
  assert.equal(await senderContext.senderHealth(null), '');
  assert.equal(sent.length, 2, 'a report awaited in an old room cannot publish into its replacement');
});

test('receiver diagnostics forward decoding, rendering and freeze counters from the active track', async () => {
  const posted = [];
  const track = { sid: 'current-screen' };
  const stats = new Map([['in', { type: 'inbound-rtp', kind: 'video', id: 'in', timestamp: 2000,
    framesDecoded: 100, totalDecodeTime: 0.8, framesDropped: 2, freezeCount: 1,
    totalFreezesDuration: 0.3, jitterBufferDelay: 0.5, jitterBufferEmittedCount: 100,
    totalAssemblyTime: 0.2, framesAssembledFromMultiplePackets: 100 }]]);
  const scope = vm.createContext({ screenStatsEnabled: true, remoteStatsInFlight: false,
    remoteShareVideoTrack: track, statsEpoch: 1, tracks: {},
    videoStatsReport: async () => stats,
    playbackSample: () => ({ playbackId: 'tile', renderFrames: 100, renderDropped: 3 }),
    statsSampleKey: () => 'track/1/in', post: (kind, data) => posted.push({ kind, data }) });
  const begin = bridge.indexOf('  async function pollRemoteScreenStats()');
  const finish = bridge.indexOf('  function setStatsEnabled(', begin);
  assert.ok(finish > begin);
  vm.runInContext(bridge.slice(begin, finish), scope);
  await scope.pollRemoteScreenStats();
  assert.equal(posted.length, 1);
  assert.equal(posted[0].data.totalDecodeTime, 0.8);
  assert.equal(posted[0].data.renderDropped, 3);
  assert.equal(posted[0].data.freezeDurationSeconds, 0.3);
  assert.equal(posted[0].data.jitterBufferDelay, 0.5);
  assert.equal(posted[0].data.totalAssemblyTime, 0.2);
  scope.videoStatsReport = async () => { scope.remoteShareVideoTrack = {}; return stats; };
  await scope.pollRemoteScreenStats();
  assert.equal(posted.length, 1, 'a replaced track must not publish stale receiver statistics');
});

test('ongoing playback recovery needs sustained evidence and ignores static content and missing samples', () => {
  const initial = { timestamp: 0, framesDecoded: 10, packetsReceived: 1000 };
  const state = {};
  let old = initial;
  for (let second = 1; second <= 13; second++) {
    const sample = { ...old, timestamp: second * 1000, packetsReceived: old.packetsReceived + 200 };
    assert.equal(context.playbackStalled(state, sample, old, full, second * 1000), second >= 13);
    old = sample;
  }
  const recovered = { ...old, timestamp: 14000, framesDecoded: 70 };
  assert.equal(context.playbackStalled(state, recovered, old, full, 14000), false);
  assert.equal(state.stalledSince, null);
  for (let second = 15; second <= 35; second++) {
    const still = { ...recovered, timestamp: second * 1000 };
    assert.equal(context.playbackStalled(state, still, { ...still, timestamp: still.timestamp - 1000 }, { primaryFps: 0 }, still.timestamp), false);
  }
  assert.equal(context.playbackStalled(state, { ...old, timestamp: 40000 }, old, full, 40000), false,
    'a gap in polling cannot accumulate a stall while hidden');
  assert.equal(context.playbackStalled({}, { ...old, timestamp: 14000, framesDecoded: 0 }, old, full, 14000), false,
    'decoder counter resets are not freezes');
});

test('ongoing playback watches presentation and can detect no packets when a fresh sender is producing frames', () => {
  for (const mode of ['no-packets', 'no-presentation', 'all-dropped']) {
    let old = { timestamp: 0, framesDecoded: 10, packetsReceived: 1000, playbackId: 'tile', renderFrames: 10, renderDropped: 0 };
    const state = {};
    for (let second = 1; second <= 13; second++) {
      const sample = { ...old, timestamp: second * 1000, framesDecoded: old.framesDecoded + (mode !== 'no-packets' ? 60 : 0),
        renderFrames: old.renderFrames + (mode === 'all-dropped' ? 60 : 0), renderDropped: old.renderDropped + (mode === 'all-dropped' ? 60 : 0) };
      assert.equal(context.playbackStalled(state, sample, old, full, sample.timestamp), second >= 13);
      old = sample;
    }
  }
});

test('browser diagnostics report measured rates and preserve unknown capture instead of claiming configured FPS', async () => {
  let time = 1000;
  const sent = [];
  const track = { sid: 'publisher' };
  const outbound = { type: 'outbound-rtp', kind: 'video', id: 'out', timestamp: 1000,
    frameWidth: 2560, frameHeight: 1440, framesPerSecond: 1, bytesSent: 100000,
    framesEncoded: 1, totalEncodeTime: 0.005, targetBitrate: 300000,
    transportId: 'transport', qualityLimitationReason: 'none' };
  const stats = new Map([['out', outbound], ['transport', { selectedCandidatePairId: 'selected' }],
    ['selected', { availableOutgoingBitrate: 350000, currentRoundTripTime: 0.05 }]]);
  const scope = vm.createContext({ healthReports: new Map(), localShareVideoTrack: track,
    shareBitrateBudget: 34000000, room: { localParticipant: { publishData: async bytes => sent.push(JSON.parse(new TextDecoder().decode(bytes))) } },
    screenCaptureTrack: { getSettings: () => ({ width: 2560, height: 1440, frameRate: 60 }) },
    videoStatsReport: async () => stats, statsSampleKey: () => 'publisher/out',
    Date: { now: () => time }, TextEncoder, console });
  vm.runInContext(bridge.slice(start, end), scope);
  await scope.senderHealth(null);
  assert.equal(sent[0].captureFps, 0, 'configured 60 FPS does not prove actual capture');
  assert.equal(sent[0].lowBitrate, false);
  outbound.mediaSourceId = 'source';
  stats.set('source', { framesPerSecond: 60 });
  for (let i = 2; i <= 5; i++) {
    time = i * 1000; outbound.timestamp = time; outbound.bytesSent += 100000;
    outbound.framesEncoded += 1; outbound.totalEncodeTime += 0.005;
    await scope.senderHealth(null);
  }
  const report = sent.at(-1);
  assert.equal(report.version, 2);
  assert.equal(report.bitrateBps, 800000);
  assert.equal(report.targetBitrateBps, 300000);
  assert.equal(report.configuredBitrateBps, 34000000);
  assert.equal(report.uplinkEstimateBps, 350000);
  assert.equal(report.transportRttMs, 50);
  assert.equal(report.lowBitrate, true);
  assert.equal(report.outputSlow, true);
  assert.ok(Math.abs(report.encodeMs - 5) < 0.001);
});
