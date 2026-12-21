// Draws each key as a 144 × 144 SVG that shows what Fono is doing right now.
// Colours and glyphs match the app (src/theme.rs and src/icons.rs).

const color = {
  base: '#161617', tile: '#262627', paper: '#f2f2f0', ink: '#212122',
  soft: '#9d9c98', dim: '#48484a', red: '#ff8989', redTile: '#3b2220',
};

const glyph = {
  mark: '<path stroke-width="2.9" d="M3 11v3m4.5-7v11M12 3v18m4.5-14v10M21 10v3"/>',
  mic: '<rect x="9" y="2" width="6" height="13" rx="3"/><path d="M5 10v1a7 7 0 0 0 14 0v-1M12 18v4M9 22h6"/>',
  mute: '<path d="M3 3l18 18M5 11a7 7 0 0 0 11.6 5.3M12 18v4M9 22h6M19 11l-.2 1.8M9 9v3a3 3 0 0 0 4 2.8L9 9ZM9 4a3 3 0 0 1 6 1v5"/>',
  headphones: '<path d="M3 15v-3a9 9 0 1 1 18 0v3"/><rect x="3" y="12" width="5" height="8" rx="2"/><rect x="16" y="12" width="5" height="8" rx="2"/>',
  power: '<path d="M12 3v9M7 5.8a8.3 8.3 0 1 0 10 0"/>',
  play: '<path d="M7.5 5.8a1 1 0 0 1 1.5-.9l10 6.2a1 1 0 0 1 0 1.8L9 19.1a1 1 0 0 1-1.5-.9z" fill="currentColor"/>',
  stop: '<rect x="5" y="5" width="14" height="14" rx="2" fill="currentColor"/>',
};

let german = true;
const t = (de, en) => (german ? de : en);

function escape(text) {
  return String(text).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
}

function icon(name, ink, side, x, y) {
  const scale = side / 24;
  return `<g transform="translate(${x} ${y}) scale(${scale})" color="${ink}" fill="none" stroke="${ink}" ` +
    `stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">${glyph[name]}</g>`;
}

function text(value, ink, y, size = 21, weight = 600) {
  return `<text x="72" y="${y}" fill="${ink}" font-family="Segoe UI, sans-serif" font-size="${size}" ` +
    `font-weight="${weight}" text-anchor="middle">${escape(value)}</text>`;
}

function svg(bg, body) {
  const image = `<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144" viewBox="0 0 144 144">` +
    `<rect width="144" height="144" fill="${bg}"/>${body}</svg>`;
  return 'data:image/svg+xml;base64,' + Buffer.from(image).toString('base64');
}

// A simple key: big glyph and a short word below. Without a word the glyph sits in the middle.
function plain(bg, ink, name, word, sub, custom) {
  if (custom) return svg(bg, icon(name, ink, 64, 40, 40));
  return svg(bg, icon(name, ink, 56, 44, 20) + text(word, ink, 106) + (sub ? text(sub, ink, 128, 15, 400) : ''));
}

// Cuts a clip name into at most two short lines.
function lines(name, width = 11) {
  const len = s => Array.from(s).length;
  const cut = s => (len(s) > width ? Array.from(s).slice(0, width - 1).join('') + '…' : s);
  const words = String(name).split(/\s+/).filter(Boolean);
  let first = '', i = 0;
  while (i < words.length && len(first ? first + ' ' + words[i] : words[i]) <= width) {
    first = first ? first + ' ' + words[i] : words[i];
    i++;
  }
  if (!first) {
    const chars = Array.from(words.join(' '));
    return [chars.slice(0, width).join(''), cut(chars.slice(width).join('').trim())].filter(Boolean);
  }
  return [first, cut(words.slice(i).join(' '))].filter(Boolean);
}

function clip(settings, state, custom) {
  const name = settings.clipName || '';
  const progress = state?.playing?.[settings.clipKey];
  const playing = progress !== undefined;
  const bg = playing ? color.paper : state ? color.tile : color.base;
  const ink = playing ? color.ink : state ? color.paper : color.soft;
  let body = icon(playing ? 'mark' : 'play', playing ? color.ink : state ? color.soft : color.dim, 34, 55, 16);
  if (!custom) {
    const rows = name ? lines(name) : [t('Clip wählen', 'Pick a clip')];
    const top = rows.length === 1 ? 92 : 82;
    rows.forEach((row, i) => (body += text(row, name ? ink : color.soft, top + i * 23, 20)));
  }
  if (playing) {
    const width = Math.round(112 * Math.min(1, Math.max(0, progress)));
    body += `<rect x="16" y="126" width="112" height="6" rx="3" fill="${color.ink}" opacity=".18"/>`;
    body += `<rect x="16" y="126" width="${width}" height="6" rx="3" fill="${color.ink}"/>`;
  } else if (!state) {
    body += text(t('Fono aus', 'Fono off'), color.dim, 133, 14, 400);
  }
  return svg(bg, body);
}

const words = {
  mix: () => ({icon: 'power', name: 'Mix', on: t('Mix an', 'Mix on'), off: t('Mix aus', 'Mix off')}),
  monitor: () => ({icon: 'headphones', name: t('Mithören', 'Monitor'), on: t('Mithören', 'Monitor'), off: t('Mithören', 'Monitor'), sub: [t('an', 'on'), t('aus', 'off')]}),
};

// What a press does, shown small on fixed-mode keys so on and off keys are easy to tell apart.
function hint(kind, mode) {
  if (mode === 'toggle') return '';
  const table = {
    mix: [t('starten', 'start'), t('stoppen', 'stop')],
    mute: [t('stumm', 'mute'), t('einschalten', 'unmute')],
    monitor: [t('einschalten', 'turn on'), t('ausschalten', 'turn off')],
  };
  return table[kind]?.[mode === 'on' ? 0 : 1] || '';
}

function render(kind, mode, settings, state, custom) {
  if (kind === 'clip') return clip(settings, state, custom);
  const offline = !state;
  if (kind === 'stop') {
    const busy = state?.busy;
    if (offline) return plain(color.base, color.dim, 'stop', t('Stopp', 'Stop'), t('Fono aus', 'Fono off'), custom);
    return plain(busy ? color.paper : color.tile, busy ? color.ink : color.soft, 'stop', t('Stopp', 'Stop'), '', custom);
  }
  if (kind === 'mute') {
    if (offline) return plain(color.base, color.dim, 'mic', t('Mikro', 'Mic'), t('Fono aus', 'Fono off'), custom);
    const sub = hint(kind, mode);
    return state.muted
      ? plain(color.redTile, color.red, 'mute', t('Stumm', 'Muted'), sub, custom)
      : plain(color.paper, color.ink, 'mic', t('Mikro an', 'Mic on'), sub, custom);
  }
  const w = words[kind]?.();
  if (!w) return svg(color.base, '');
  if (offline) return plain(color.base, color.dim, w.icon, w.name, t('Fono aus', 'Fono off'), custom);
  const on = kind === 'mix' ? state.mix : state.monitor;
  const sub = hint(kind, mode) || (w.sub ? w.sub[on ? 0 : 1] : '');
  return on
    ? plain(color.paper, color.ink, w.icon, w.on, sub, custom)
    : plain(color.tile, color.soft, w.icon, w.off, sub, custom);
}

function language(code) {
  german = !code || String(code).toLowerCase().startsWith('de');
}

module.exports = {render, language, lines};
