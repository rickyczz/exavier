// SPDX-License-Identifier: GPL-3.0-or-later
const root = document.documentElement,
  app = document.getElementById('app'),
  modal = document.getElementById('dialog');
const bridge = window.chrome?.webview;
const send = (type, extra = {}) => bridge?.postMessage({ type, ...extra });
const esc = (value) =>
  String(value ?? '').replace(
    /[&<>"']/g,
    (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]
  );
const attr = esc,
  cap = (s) => (s ? s[0].toUpperCase() + s.slice(1) : '');
const clamp = (n, a, b) => Math.min(b, Math.max(a, Number(n) || 0));
const now = () => Date.now() / 1000;
const known = (n) => typeof n === 'number' && Number.isFinite(n);
const fmt = (n, d = 0) =>
  known(n) ? n.toLocaleString(undefined, { maximumFractionDigits: d, minimumFractionDigits: d }) : '—';
const pct = (n) => (known(n) ? fmt(n) + '%' : '—');
function bytes(n, precision = 1) {
  if (!known(n)) return '—';
  const unit = clamp(Math.floor(Math.log2(Math.max(1, n)) / 10), 0, 5);
  return fmt(n / 1024 ** unit, unit ? precision : 0) + ' ' + ['B', 'KB', 'MB', 'GB', 'TB', 'PB'][unit];
}
const shortNumber = (n) =>
  known(n) ? Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 }).format(n) : '—';
function clockTime(n, pad = true) {
  if (!known(n)) return '—';
  n = Math.max(0, Math.floor(n));
  return [Math.floor(n / 3600) || null, Math.floor(n / 60) % 60, n % 60]
    .filter((v) => v != null)
    .map((v, i) => String(v).padStart(i || pad ? 2 : 1, '0'))
    .join(':');
}
function duration(n) {
  if (!known(n)) return '—';
  if (n >= 86400) return Math.floor(n / 86400) + 'd ' + Math.floor((n % 86400) / 3600) + 'h';
  if (n >= 3600) return Math.floor(n / 3600) + 'h ' + Math.floor((n % 3600) / 60) + 'm';
  return Math.max(1, Math.floor(n / 60)) + ' min';
}
function relative(ts) {
  if (!ts) return 'No recent activity';
  const diff = now() - ts;
  return diff < 60 ? 'Just now' : duration(diff) + ' ago';
}
const defs = CATALOG.map(([id, group, icon, title, desc, section, energy]) => ({
  id,
  group,
  icon,
  title,
  desc,
  section,
  energy,
}));
const features = Object.fromEntries(defs.map((f) => [f.id, f]));
const sensitive = ['audioPriority', 'notchAgents', 'clipboardHistory', 'focusMouse', 'autoClear', 'alerts'];
const sections = {
  keepAwake: ['Keep awake', 'moon-star'],
  mixer: ['Sound', 'sliders-horizontal'],
  system: ['System', 'cpu'],
  network: ['Network', 'globe'],
  disk: ['Storage', 'hard-drive'],
  power: ['Power', 'zap'],
  utilities: ['Utilities', 'wrench'],
  controls: ['Controls', 'toggle-left'],
};
const S = {
  kind: 'panel',
  prefs: {},
  lib: { notes: [], snippets: [], script: '' },
  stats: {},
  history: {},
  audio: {},
  media: {},
  usage: [],
  clipboard: [],
  shelf: [],
  windows: [],
  timers: {},
  displays: [],
  downloads: [],
  shortcuts: {},
  device: {},
  speech: {},
  encoder: {},
  video: {},
  picker: null,
};
let P = S.prefs;
const ui = {
  page: 'features',
  tab: 'system',
  detail: '',
  sub: '',
  expanded: new Set(),
  query: '',
  featureFilter: 'all',
  settingsQuery: '',
  searchIndex: 0,
  windowFilter: '',
  windowDisplay: 'all',
  note: 0,
  snippet: -1,
  reading: false,
  agent: '',
  island: 'music',
  islandOpen: false,
  pinnedIsland: false,
  route: '',
  dayOffset: 0,
  layout: '',
  temp: {},
  help: false,
  color: '',
  dirty: false,
};
const installed = (id) => P.installed?.includes(id) ?? false;
const active = (id) => installed(id) && !P.disabled.includes(id);
// Some extensions operate on another tool. Keep removal independent and
// offer only the missing pieces, with an explicit choice for every install.
function requiredTools(id) {
  if (!active(id)) return null;
  if (id === 'alerts' && !active('monitorCPU') && !active('monitorMemory')) {
    return [
      'Choose a reading to monitor. Alerts work with the processor, memory or both.',
      ['monitorCPU', 'monitorMemory'],
    ];
  }
  if (id === 'notchGestures' && !active('notch')) {
    return ['Turn on Dynamic Island to use swipe and scroll controls.', ['notch']];
  }
  if (id === 'notchLiveEqualizer') {
    const missing = ['notch', 'music'].filter((key) => !active(key));
    if (missing.length) return ['The meter follows Now playing in the compact Dynamic Island.', missing];
    if (!P.islandSections.includes('music'))
      return ['Show Now playing in Dynamic Island to display the meter.', ['music']];
  }
  return null;
}
function setupHelp(id) {
  const needed = requiredTools(id);
  if (!needed) return '';
  const [message, tools] = needed,
    f = features[id];
  if (S.kind !== 'settings')
    return empty(f.icon, f.title, message, btn('Open settings', 'settings', id, 'primary'));
  const buttons = tools.map((key) => {
    const label = active(key) ? 'Show ' : installed(key) ? 'Enable ' : 'Install ';
    return btn(label + features[key].title, 'addRequirement', id + ':' + key, '', 'plus');
  });
  return empty(f.icon, f.title, message, buttons.join(''));
}
const visibleTabs = () => {
  const tabs = P.order.filter(
    (id) => !P.hidden.includes(id) && defs.some((f) => f.section === id && f.id !== 'notch' && installed(f.id))
  );
  if (!tabs.length && installed('notch') && !P.hidden.includes('utilities')) return ['utilities'];
  return tabs;
};
const icon = (name, size = 16, cls = '') =>
  `<svg aria-hidden="true" class="icon ${cls}" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.95">${ICONS[name] || ICONS['circle-help']}</svg>`;
const action = (a, v = '', label = '') =>
  `data-a="${attr(a)}" data-v="${attr(v)}"${label ? ' title="' + attr(label) + '" aria-label="' + attr(label) + '"' : ''}`;
const tool = (i, label, a, v = '', cls = '', size = 15, disabled = false) =>
  `<button class="tool-btn ${cls}" ${action(a, v, label)} ${disabled ? 'disabled' : ''}>${icon(i, size)}</button>`;
const btn = (name, a, v = '', cls = '', i = '', disabled = false) =>
  `<button class="btn ${cls}" ${action(a, v)} ${disabled ? 'disabled' : ''}>${i ? icon(i, 14) : ''}${esc(name)}</button>`;
const toggle = (a, v, on, label, sm = false) =>
  `<button class="toggle ${sm ? 'sm' : ''}" role="switch" aria-checked="${!!on}" ${action(a, v, label)}></button>`;
const meter = (n, color = 'var(--accent)') =>
  `<span class="track" role="meter" aria-label="Utilization" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${clamp(n, 0, 100)}" style="--bar:${color};--fill:${clamp(n, 0, 100)}%"><i></i></span>`;
function range(label, k, v, min = 0, max = 100, step = 1, cls = '', extra = '') {
  v = clamp(v, min, max);
  return `<input aria-label="${attr(label)}" title="${attr(label)}" class="${cls}" type="range" min="${min}" max="${max}" step="${step}" value="${v}" data-k="${attr(k)}" style="--fill:${((v - min) / (max - min)) * 100}%" ${extra}>`;
}
const opts = (items, v) =>
  items
    .map(
      ([id, name]) =>
        `<option value="${attr(id)}" ${String(id) === String(v) ? 'selected' : ''}>${esc(name)}</option>`
    )
    .join('');
const select = (key, label, v, items, cls = '') =>
  `<select class="${cls}" data-k="${attr(key)}" aria-label="${attr(label)}" title="${attr([label, items.find(([id]) => String(id) === String(v))?.[1]].filter(Boolean).join(' · '))}">${opts(items, v)}</select>`;
const segment = (key, v, items, cls = '') =>
  `<div class="segment ${cls}">${items.map(([id, title]) => `<button ${action('segment', key + ':' + id)} aria-pressed="${id === v}" class="${id === v ? 'on' : ''}">${esc(title)}</button>`).join('')}</div>`;
const head = (label, end = '') => `<div class="subhead"><span>${esc(label)}</span>${end}</div>`;
const empty = (i, title, body = '', buttons = '') =>
  `<div class="empty stack card">${icon(i, 26)}<h2>${esc(title)}</h2>${body ? `<p class="hint">${esc(body)}</p>` : ''}${buttons}</div>`;
const item = (i, title, desc, a, v = '', end = '', cls = '') =>
  `<button class="item ${cls}" ${action(a, v)}>${icon(i, 18)}<span class="grow"><strong>${esc(title)}</strong>${desc ? `<span class="hint">${esc(desc)}</span>` : ''}</span><span class="end">${end || icon('chevron-right', 14)}</span></button>`;
const search = (key, placeholder, val) =>
  `<label class="search">${icon('search', 14)}<input type="search" aria-label="${attr(placeholder)}" placeholder="${attr(placeholder)}" data-k="${key}" value="${attr(val)}" spellcheck="false"></label>`;
function patch(obj) {
  Object.assign(P, obj);
  send('prefs', { patch: obj });
  applyTheme();
  render();
}
function openSettings(page = 'features') {
  send('show', { kind: 'settings', page });
}
function showTool(id) {
  if (!installed(id)) {
    openSettings('features');
    return;
  }
  if (!active(id)) {
    enable(id, () => showTool(id));
    return;
  }
  if (id === 'commandBar' || id === 'quickLauncher' || id === 'radialMenu') {
    send('show', { kind: 'command', page: id });
    return;
  }
  if (S.kind !== 'panel') {
    send('show', { kind: 'panel', page: id });
    return;
  }
  ui.detail = id;
  ui.sub = '';
  ui.query = '';
  ui.windowFilter = '';
  ui.windowDisplay = 'all';
  if (['windowLayout', 'switcher', 'quitApps'].includes(id)) send('windows');
  if (id === 'notchDownloads') send('downloads');
  if (id === 'brightness') send('displays');
  if (id === 'notchAccessories') send('accessories');
  if (id === 'connectedDevices') send('peripherals');
  if (id === 'uninstaller') {
    ui.temp.appLimit = 30;
    send('programs');
  }
  if (['mouseAcceleration', 'scrollSpeed'].includes(id)) send('mouse');
  if (id === 'notchAgents') send('usage');
  if (id === 'teleprompter') send('speechInfo');
  if (id === 'screenOCR' && !ui.temp.languages && !ui.temp.ocrBusy) send('ocr', { action: 'languages' });
  render();
}
let noticeTimer, askConfirm;
function notice(msg, error = false) {
  const node = document.getElementById('notice');
  node.textContent = msg;
  node.className = error ? 'visible error' : 'visible';
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(
    () => {
      node.className = '';
    },
    error ? 4800 : 2300
  );
}
function ask(title, description, label, then, danger = false) {
  askConfirm = then;
  modal.innerHTML = `<div class="stack"><h2>${esc(title)}</h2><p class="hint">${esc(description)}</p><div class="buttons">${btn('Cancel', 'cancel')}${btn(label, 'confirm', '', danger ? 'danger' : 'primary')}</div></div>`;
  modal.showModal();
}
const consentMessages = {
  audioPriority:
    'Watch for device changes while Exavier runs. When your highest-ranked connected speaker or microphone changes, switch the Windows default. Communications devices keep their separate settings. You choose which devices to rank.',
  notchAgents:
    'Read usage counters, model names, activity and reported limits from selected local AI logs. Project names are hidden by default. No prompts or responses are saved. Nothing is sent online.',
  clipboardHistory:
    'Newly copied text can include private information. Exavier keeps text in memory for this session only. Turning it off clears the history, including pins.',
  autoClear:
    'Clear the current Windows clipboard after your chosen delay if its contents have not changed. Saved history is separate.',
  focusMouse: 'Activate windows when the pointer rests over them. No clicks or keys are recorded.',
  alerts:
    'Continue sampling enabled CPU and memory metrics while the panel is hidden. Windows notifications appear after sustained high usage.',
};
function enable(id, after) {
  if (!installed(id)) {
    install(id);
    return;
  }
  const on = !active(id);
  const change = () => {
    patch({ disabled: on ? P.disabled.filter((v) => v !== id) : Array.from(new Set([...P.disabled, id])) });
    if (on) after?.();
  };
  if (on && sensitive.includes(id))
    ask('Enable ' + features[id].title + '?', consentMessages[id], 'Enable', change);
  else change();
}
function install(id) {
  const removing = installed(id);
  if (id === 'videoTools') {
    if (S.encoder.downloading) {
      send('encoder', { action: 'cancel' });
      return;
    }
    if (removing && S.encoder.exists) {
      encoderAction('remove');
      return;
    }
    if (!removing && !S.encoder.installed) {
      encoderAction('download');
      return;
    }
  }
  const change = () => {
    let ids = removing ? P.installed.filter((v) => v !== id) : [...P.installed, id];
    let disabled = P.disabled;
    if (sensitive.includes(id) && !disabled.includes(id)) disabled = [...disabled, id];
    patch({ installed: ids, disabled });
    notice(
      features[id].title +
        (removing
          ? ' uninstalled'
          : sensitive.includes(id)
            ? ' installed · Turn on to allow access'
            : ' installed')
    );
  };
  if (
    removing &&
    active(id) &&
    ['clipboardHistory', 'shelf', 'keepAwake', 'notchTimer', 'teleprompter'].includes(id)
  ) {
    ask(
      'Uninstall ' + features[id].title + '?',
      'Any active session for this feature will end. Saved preferences are kept.',
      'Uninstall',
      change,
      true
    );
  } else change();
}
function luminance(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const part = parseInt(hex.slice(i, i + 2), 16) / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
const solidInk = (hex) => (luminance(hex) > 0.179 ? '#000000' : '#ffffff');
function applyTheme() {
  const paint = S.kind === 'island' ? P.islandColor : S.kind === 'reader' ? '' : P.panelColor;
  const solid = /^#[0-9a-f]{6}$/i.test(paint);
  const light = solid
    ? solidInk(paint) === '#000000'
    : (P.theme === 'light' || (P.theme === 'system' && matchMedia('(prefers-color-scheme: light)').matches)) &&
      !['island', 'reader'].includes(S.kind);
  root.classList.toggle('solid', solid);
  if (solid) {
    const tone = luminance(paint),
      ink = solidInk(paint);
    const contrast = (v, w) => (Math.max(v, w) + 0.05) / (Math.min(v, w) + 0.05);
    root.style.setProperty('--paint', paint);
    root.style.setProperty('--ink', ink);
    root.style.setProperty(
      '--label-mix',
      contrast(tone, light ? 0 : 1) > 11 ? '71%' : contrast(tone, light ? 0 : 1) > 7 ? '84%' : '100%'
    );
    root.style.setProperty('--card-tone', tone > 0.64 || (tone > 0.09 && tone <= 0.179) ? 'black' : 'white');
    root.style.setProperty(
      '--contrast-accent',
      contrast(luminance(P.accent), tone) > 3.5 ? P.accent : 'color-mix(in srgb,var(--ink) 78%,var(--accent))'
    );
  }
  root.classList.toggle('light', light);
  root.classList.toggle('compact', P.compact);
  root.classList.toggle('reduced', P.reducedMotion);
  root.style.fontSize = ((S.kind === 'settings' ? 13 : 12) * (P.textScale || 100)) / 100 + 'px';
  root.style.setProperty('--accent', P.accent);
  const rgb = [1, 3, 5].map((i) => parseInt(P.accent.slice(i, i + 2), 16));
  const lum = (0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]) / 255;
  root.style.setProperty(
    '--action',
    lum > 0.75 && light ? 'color-mix(in srgb,var(--accent) 69%,black)' : P.accent
  );
  root.style.setProperty('--accent-ink', lum > 0.59 && !(lum > 0.75 && light) ? '#131315' : 'white');
}
matchMedia('(prefers-color-scheme: light)').addEventListener('change', () => {
  if (P.accent) applyTheme();
});
// Patch only changed DOM nodes. Live readings must not disturb text selection,
// requested focus, drag operations or the scroll position of an open card.
let held = null;
function reconcile(old, fresh) {
  if (!old || !fresh) return;
  if (
    old.nodeType !== fresh.nodeType ||
    old.nodeName !== fresh.nodeName ||
    (old.nodeType === 1 && (old.dataset.key !== fresh.dataset.key || old.dataset.k !== fresh.dataset.k))
  ) {
    old.replaceWith(fresh);
    return;
  }
  if (old.nodeType !== 1) {
    if (old.nodeValue !== fresh.nodeValue) old.nodeValue = fresh.nodeValue;
    return;
  }
  if (old === held || old.hasAttribute('data-persist')) return;
  const control = ['INPUT', 'TEXTAREA', 'SELECT'].includes(old.nodeName);
  if (control && old === document.activeElement && old.type !== 'range') return;
  if (control && old === document.activeElement && old.matches(':active')) return;
  for (const a of [...old.attributes]) if (!fresh.hasAttribute(a.name)) old.removeAttribute(a.name);
  for (const a of fresh.attributes) if (old.getAttribute(a.name) !== a.value) old.setAttribute(a.name, a.value);
  if (control && old.nodeName !== 'SELECT' && old.value !== fresh.value) old.value = fresh.value;
  if (old.nodeName === 'TEXTAREA') return;
  if (old.nodeName === 'SELECT') {
    if (old.innerHTML !== fresh.innerHTML) old.innerHTML = fresh.innerHTML;
    if (old.value !== fresh.value) old.value = fresh.value;
    return;
  }
  const children = [...fresh.childNodes];
  for (let i = 0; i < children.length; i++) {
    const prev = old.childNodes[i];
    if (!prev) old.append(children[i]);
    else reconcile(prev, children[i]);
  }
  while (old.childNodes.length > children.length) old.lastChild.remove();
}
const template = document.createElement('template');
let prevRoute = '',
  lastSize = '',
  sizeFrame;
function expandedHeight(el) {
  const inside = el.querySelector('.island-inside'),
    scroll = inside.querySelector('.island-scroll');
  const overhead =
    scroll.getBoundingClientRect().top -
    inside.getBoundingClientRect().top +
    parseFloat(getComputedStyle(inside).paddingBottom);
  return Math.ceil(overhead + Math.min(510, scroll.firstElementChild.getBoundingClientRect().height));
}
function measure() {
  cancelAnimationFrame(sizeFrame);
  sizeFrame = requestAnimationFrame(() => {
    const el = app.firstElementChild;
    if (!el || S.kind === 'settings' || S.kind === 'reader') return;
    let w = P.width,
      h = 0;
    if (S.kind === 'island') {
      w = ui.islandOpen ? ui.previewWidth || P.islandWidth : collapsedWidth();
      if (ui.islandOpen) {
        h = expandedHeight(el);
      } else h = 35;
    } else if (S.kind === 'command' && ui.page === 'radialMenu') {
      w = h = 356;
    } else if (S.kind === 'command') {
      w = 548;
      const scroll = el.querySelector('.command-scroll');
      h = Math.min(
        480,
        Math.ceil(
          el.firstElementChild.getBoundingClientRect().height -
            scroll.getBoundingClientRect().height +
            Math.min(379, scroll.firstElementChild.getBoundingClientRect().height)
        ) + 2
      );
    } else {
      const wrap = el.querySelector('.scroll'),
        content = el.querySelector('.content-inner');
      if (!wrap || !content) return;
      h = Math.ceil(
        el.getBoundingClientRect().height -
          wrap.getBoundingClientRect().height +
          content.getBoundingClientRect().height
      );
    }
    const key = [w, h, ui.islandOpen].join('.');
    if (lastSize !== key && h > 0) {
      lastSize = key;
      send('size', { w, h, expanded: ui.islandOpen });
    }
  });
}
function render() {
  if (!P.installed) return;
  let html, route;
  if (S.kind === 'panel') {
    html = panel();
    route = 'p/' + ui.tab + '/' + ui.detail;
  }
  if (S.kind === 'settings') {
    html = settings();
    route = 's/' + ui.page;
  }
  if (S.kind === 'island') {
    html = island();
    route = 'i/' + ui.islandOpen + '/' + ui.island;
  }
  if (S.kind === 'command') {
    html = commandView();
    route = 'c/' + ui.page;
  }
  if (S.kind === 'reader') {
    html = readerView();
    route = 'r';
  }
  if (!html) return;
  if (route !== prevRoute || !P.livePreviews || !active('switcher')) stopWindowPreview();
  if (route !== prevRoute || !app.firstElementChild) {
    app.innerHTML = html;
    const scroll = app.querySelector('.scroll,.settings-body,.island-scroll');
    if (scroll) scroll.scrollTop = 0;
    if (S.kind === 'command') requestAnimationFrame(() => app.querySelector('input[type=search]')?.focus());
    prevRoute = route;
  } else {
    template.innerHTML = html;
    reconcile(app.firstElementChild, template.content.firstElementChild);
  }
  if (S.kind === 'reader') drawReader(true);
  measure();
  paintClock();
}
