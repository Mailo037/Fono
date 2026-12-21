const WebSocket = require('ws');
const keys = require('./keys');

// FONO_CONTROL is only for tests.
const base = process.env.FONO_CONTROL || 'http://127.0.0.1:47832';
const prefix = 'com.fono.streamdeck.';
// Older keys keep working: they are the same action with a fixed mode.
const legacy = {
  mix_on: ['mix', 'on'], mix_off: ['mix', 'off'],
  mute_on: ['mute', 'on'], mute_off: ['mute', 'off'],
  monitor_on: ['monitor', 'on'], monitor_off: ['monitor', 'off'],
};
const commands = {
  mix: {toggle: s => ({command: 'set_mix', on: !s.mix}), on: {command: 'set_mix', on: true}, off: {command: 'set_mix', on: false}},
  mute: {toggle: s => ({command: 'set_mute', on: !s.muted}), on: {command: 'set_mute', on: true}, off: {command: 'set_mute', on: false}},
  monitor: {toggle: s => ({command: 'set_monitor', on: !s.monitor}), on: {command: 'set_monitor', on: true}, off: {command: 'set_monitor', on: false}},
};

const arg = name => process.argv[process.argv.indexOf(name) + 1];
try {
  keys.language(JSON.parse(arg('-info')).application.language);
} catch {}
const ws = new WebSocket('ws://127.0.0.1:' + arg('-port'));
const send = data => {
  if (ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify(data));
};
ws.on('open', () => send({event: arg('-registerEvent'), uuid: arg('-pluginUUID')}));

// Keys on screen: context -> {kind, mode, settings, action, custom, drawn}
const shown = new Map();
let state = null;

async function get(path) {
  const response = await fetch(base + path, {signal: AbortSignal.timeout(2000)});
  if (!response.ok) throw Error('Fono unavailable');
  return response.json();
}

async function post(body) {
  const response = await fetch(base + '/command', {
    method: 'POST', headers: {'content-type': 'application/json'},
    body: JSON.stringify(body), signal: AbortSignal.timeout(2000),
  });
  if (!response.ok) throw Error('Command rejected');
}

function draw(context) {
  const key = shown.get(context);
  if (!key) return;
  const image = keys.render(key.kind, key.mode, key.settings, state, key.custom);
  if (image === key.drawn) return;
  key.drawn = image;
  send({event: 'setImage', context, payload: {image, target: 0}});
}

function drawAll() {
  for (const context of shown.keys()) draw(context);
}

// Ask Fono for its state while keys are visible. Quick while it runs, slow when it is closed.
let timer = null, polling = false, again = false;
async function poll() {
  clearTimeout(timer);
  timer = null;
  if (polling) {
    again = true;
    return;
  }
  if (!shown.size) return;
  polling = true;
  try {
    state = await get('/state');
  } catch {
    state = null;
  } finally {
    polling = false;
  }
  drawAll();
  if (again) {
    again = false;
    return poll();
  }
  timer = setTimeout(poll, state ? 350 : 2000);
}

async function press(key) {
  if (key.kind === 'clip') {
    let clipKey = key.settings.clipKey;
    if (!clipKey) {
      // Settings from very old versions only stored the clip number.
      const clip = (await get('/clips')).find(c => c.id === Number(key.settings.clipId));
      if (!clip) throw Error('Select a clip');
      clipKey = clip.key;
    }
    return post({command: 'play_key', key: clipKey});
  }
  if (key.kind === 'stop') return post({command: 'stop_clips'});
  const current = state || await get('/state');
  const command = commands[key.kind][key.mode] || commands[key.kind].toggle;
  return post(typeof command === 'function' ? command(current) : command);
}

async function handle({context, action, event, payload}) {
  if (!action?.startsWith(prefix)) return;
  const type = action.slice(prefix.length);
  const [kind, fixed] = legacy[type] || [type];
  const settings = payload?.settings || {};
  const mode = fixed || settings.mode || 'toggle';

  if (event === 'willAppear' || event === 'didReceiveSettings') {
    const old = shown.get(context);
    shown.set(context, {kind, mode, settings, action, custom: old?.custom ?? false, drawn: null});
    if (event === 'willAppear') send({event: 'setTitle', context, payload: {title: '', target: 0}});
    draw(context);
    if (!timer) poll();
  }
  if (event === 'titleParametersDidChange') {
    const key = shown.get(context);
    if (key) {
      key.custom = Boolean(payload?.title);
      key.drawn = null;
      draw(context);
    }
  }
  if (event === 'willDisappear') shown.delete(context);
  if (event === 'sendToPlugin' && kind === 'clip') {
    const clips = await get('/clips').catch(() => null);
    send({event: 'sendToPropertyInspector', action, context, payload: {clips}});
  }
  if (event === 'keyDown') {
    await press(shown.get(context) || {kind, mode, settings});
    setTimeout(poll, 60);
  }
}

ws.on('message', raw => {
  const message = JSON.parse(raw);
  handle(message).catch(() => send({event: 'showAlert', context: message.context}));
});
