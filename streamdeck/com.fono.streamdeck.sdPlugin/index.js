const WebSocket = require('ws');
const base = 'http://127.0.0.1:47832';
const prefix = 'com.fono.streamdeck.';
const commands = {
  mix: {command:'toggle_mix'}, mix_on: {command:'set_mix', on:true}, mix_off: {command:'set_mix', on:false},
  mute: {command:'toggle_mute'}, mute_on: {command:'set_mute', on:true}, mute_off: {command:'set_mute', on:false},
  monitor: {command:'toggle_monitor'}, monitor_on: {command:'set_monitor', on:true}, monitor_off: {command:'set_monitor', on:false},
  stop: {command:'stop_clips'}
};
const args = process.argv;
const arg = name => args[args.indexOf(name) + 1];
const ws = new WebSocket('ws://127.0.0.1:' + arg('-port'));
const send = data => {
  if (ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify(data));
};
ws.on('open', () => send({event:arg('-registerEvent'), uuid:arg('-pluginUUID')}));

async function list() {
  const response = await fetch(base + '/clips', {signal:AbortSignal.timeout(3000)});
  if (!response.ok) throw Error('Fono unavailable');
  return response.json();
}

async function handle({context, action, event, payload}) {
  if (!action?.startsWith(prefix)) return;
  const type = action.slice(prefix.length);
  const settings = payload?.settings || {};
  if (event === 'sendToPlugin' && type === 'clip') {
    const clips = await list().catch(() => null);
    send({event:'sendToPropertyInspector', action, context, payload:{clips}});
  }
  if (type === 'clip' && ['willAppear','didReceiveSettings'].includes(event)) {
    const name = settings.clipName || 'Clip';
    const title = Array.from(name).length > 10 ? Array.from(name).slice(0,9).join('') + '…' : name;
    send({event:'setTitle', context, payload:{title,target:0}});
  }
  if (event !== 'keyDown') return;
  let body = commands[type];
  if (type === 'clip') {
    const clips = await list();
    const clip = clips.find(c => settings.clipKey ? c.key === settings.clipKey : c.id === Number(settings.clipId));
    if (!clip) throw Error('Select a clip');
    body = {command:'play_key', key:clip.key};
  }
  if (!body) return;
  const response = await fetch(base + '/command', {
    method:'POST', headers:{'content-type':'application/json'},
    body:JSON.stringify(body), signal:AbortSignal.timeout(3000)
  });
  if (!response.ok) throw Error('Command rejected');
}
ws.on('message', raw => {
  const message = JSON.parse(raw);
  handle(message).catch(() => send({event:'showAlert', context:message.context}));
});
