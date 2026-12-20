const WebSocket = require('ws');

const PORT = 47832;
const actions = new Map();
let socket;

const commands = {
  'com.fono.streamdeck.mix': 'toggle_mix',
  'com.fono.streamdeck.mute': 'toggle_mute',
  'com.fono.streamdeck.monitor': 'toggle_monitor',
  'com.fono.streamdeck.stop': 'stop_clips',
  'com.fono.streamdeck.clip': 'play_clip',
};

function sendCommand(action) {
  const command = action.command;
  const settings = action.settings;
  const body = command === 'play_clip'
    ? { command, id: Number(settings.clipId || 1) }
    : { command };
  fetch(`http://127.0.0.1:${PORT}/command`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
  }).catch(() => {});
}

function title(action) {
  if (action.command === 'play_clip') return `Clip ${action.settings.clipId || 1}`;
  return ({ toggle_mix: 'Mix', toggle_mute: 'Mute', toggle_monitor: 'Monitor', stop_clips: 'Stop' })[action.command] || 'Fono';
}

function connectElgatoStreamDeckSocket(port, uuid, event, info, formData) {
  socket = new WebSocket(`ws://127.0.0.1:${port}`);
  socket.on('open', () => socket.send(JSON.stringify({ event: 'registerPlugin', uuid })));
  socket.on('message', raw => {
    const message = JSON.parse(raw);
    const action = actions.get(message.context);
    if (message.event === 'willAppear') {
      const current = { settings: message.payload.settings || {}, uuid: message.action, command: commands[message.action] || 'toggle_mix' };
      actions.set(message.context, current);
      setTitle(message.context, current);
    } else if (message.event === 'keyDown' && action) {
      sendCommand(action);
    } else if (message.event === 'didReceiveSettings' && action) {
      action.settings = message.payload.settings || {};
      setTitle(message.context, action);
    } else if (message.event === 'sendToPlugin' && action) {
      action.settings = message.payload || {};
      setTitle(message.context, action);
    } else if (message.event === 'willDisappear') {
      actions.delete(message.context);
    }
  });
}

function setTitle(context, action) {
  socket?.send(JSON.stringify({ event: 'setTitle', context, payload: { title: title(action), target: 0 }}));
}

global.connectElgatoStreamDeckSocket = connectElgatoStreamDeckSocket;

// Stream Deck starts Node with the connection parameters on the command line.
// Calling the legacy SDK entry point keeps this plugin compatible with SDK 2.
const args = process.argv;
const argument = name => {
  const index = args.indexOf(name);
  return index >= 0 ? args[index + 1] : undefined;
};
if (argument('-port')) {
  connectElgatoStreamDeckSocket(
    argument('-port'),
    argument('-pluginUUID'),
    argument('-registerEvent'),
    argument('-info'),
  );
}
