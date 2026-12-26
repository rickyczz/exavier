// SPDX-License-Identifier: GPL-3.0-or-later
const spotifyIcon = `<svg class="spotify" aria-hidden="true" viewBox="0 0 24 24"><circle cx="12" cy="12" r="11.6" fill="#1ed760"/><g fill="none" stroke="#101511" stroke-linecap="round"><path stroke-width="2.1" d="M5.2 8.5c4.4-1.3 9.2-1 13.6 1.1"/><path stroke-width="1.8" d="M6 12.1c3.9-1.1 8-.8 11.7 1.1"/><path stroke-width="1.55" d="M6.9 15.5c3.2-.8 6.5-.7 9.6.9"/></g></svg>`;
function cover(m) {
  const safe = /^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/=]+$/.test(m.art || '');
  return `<div class="cover ${m.isSpotify ? '' : 'generic'}">${safe ? `<img alt="" src="${m.art}">` : icon('music-2', 25)}</div>`;
}
function playPos() {
  const m = S.media;
  return clamp(
    (m.pos || 0) + (m.playing ? Math.max(0, now() - (m.received || now())) * (m.rate || 1) : 0),
    0,
    m.duration || 86400
  );
}
function mediaSources() {
  const options = [
    ['auto', 'Prefer Spotify'],
    ['spotify', 'Spotify only'],
    ['current', 'Windows current'],
  ];
  for (const { id, name } of S.media.sources || []) options.push([id, name]);
  if (!options.some((o) => o[0] === P.mediaSource)) options.push([P.mediaSource, 'Player offline']);
  return options;
}
function player(compact = false) {
  const m = S.media || {},
    can = m.can || {};
  if (!m.available)
    return (
      '<div class="card idle-media row">' +
      icon('music-2', 18, 'muted') +
      '<span class="grow muted">Nothing playing</span>' +
      tool('refresh-cw', 'Refresh players', 'refreshMedia') +
      '</div>'
    );
  return `<div class="card player stack tight">
    <div class="row" style="gap:11px">${cover(m)}<div class="grow"><h3 class="media-name ellipsis" title="${attr(m.title)}">${esc(m.title || m.app)}</h3><div class="hint ellipsis" title="${attr(m.artist)}">${esc(m.artist || m.album || 'Unknown artist')}</div><div class="row tight tiny" style="margin-top:3px">${m.isSpotify ? spotifyIcon : icon('music', 12)}<span class="ellipsis">${esc(m.app)}</span>${m.isSpotify ? tool('external-link', 'Open Spotify', 'launch', 'spotify', '', 12) : ''}</div></div>
    ${!compact ? tool('settings-2', 'Playback settings', 'settings', 'sound') : ''}</div>
    ${m.duration > 0 ? `<div class="timeline"><span data-pos>${clockTime(playPos(), false)}</span>${range('Playback position', 'seek', playPos(), 0, m.duration, 1, '', can.seek ? '' : 'disabled')}<span>${clockTime(m.duration, false)}</span></div>` : ''}
    <div class="transport">
      ${tool('shuffle', 'Shuffle', 'media', 'shuffle', m.shuffle ? 'is-on' : '', 15, !can.shuffle)}
      ${tool('skip-back', 'Previous track', 'media', 'previous', 'filled', 17, !can.previous)}
      ${tool(m.playing ? 'pause' : 'play', m.playing ? 'Pause' : 'Play', 'media', 'toggle', 'main', 18, !can.toggle)}
      ${tool('skip-forward', 'Next track', 'media', 'next', 'filled', 17, !can.next)}
      ${tool(m.repeat === 'one' ? 'repeat-1' : 'repeat', 'Repeat', 'media', 'repeat', m.repeat && m.repeat !== 'none' ? 'is-on' : '', 15, !can.repeat)}
    </div>
  </div>`;
}
function levelRow(id, name, d, reset = false) {
  const muted = d.mute,
    vol = known(d.volume) ? d.volume : 0;
  return `<div class="level row">${range(name + ' volume', 'volume:' + id, vol, 0, 100, 1, 'slider-glass', known(d.volume) ? '' : 'disabled')}
    <output>${pct(d.volume)}</output>
    ${reset ? tool('rotate-ccw', 'Reset to 100%', 'resetLevel', id, '', 13) : ''}
    ${tool(id === 'mic' ? (muted ? 'mic-off' : 'mic') : muted ? 'volume-x' : vol > 45 ? 'volume-2' : 'volume-1', (muted ? 'Unmute ' : 'Mute ') + name, 'mute', id, muted ? 'is-on' : '', 15, d.mute == null)}
  </div>`;
}
function deviceRow(id, name, which) {
  const d = S.audio[id];
  if (!d)
    return `<div class="stack tight"><h3>${name}</h3><p class="hint">${esc(S.audio.error || 'No connected device reported by Windows.')}</p></div>`;
  return `<div class="stack tight">
    <div class="device">${icon(id === 'out' ? 'speaker' : 'mic', 15, 'blue')}<strong class="grow">${name}</strong>
      ${
        active('soundOutputSwitcher') && d.devices?.length
          ? select(
              'device:' + id,
              name + ' device',
              d.id,
              d.devices.map((dev) => [dev.id, dev.name])
            )
          : `<span class="ellipsis muted" style="max-width:65%" title="${attr(d.name)}">${esc(d.name)}</span>`
      }</div>
    ${active(which) ? levelRow(id, name, d) : ''}
  </div>`;
}
function routeOutput(app) {
  const devices = S.audio.out?.devices || [];
  if (app.system)
    return `<span class="device-name ellipsis" title="${attr(app.device)}">${esc(app.isDefault ? 'Default' : app.device)}</span>`;
  if (app.canRoute && devices.length) {
    const items = [['', 'Default'], ...devices.map((d) => [d.id, d.name])];
    if (app.route && !devices.some((d) => d.id === app.route)) items.push([app.route, 'Disconnected']);
    return select(
      'route:' + app.id,
      app.name + ' output · ' + app.device,
      app.route || '',
      items,
      'device-name output'
    );
  }
  return `<button class="device-name ellipsis" ${action('launch', 'mixer', app.device + ' · Change in Windows volume mixer')}>${esc(app.isDefault || app.device === S.audio.out?.name ? 'Default' : app.device)}${icon('external-link', 10)}</button>`;
}
function appAvatar(app, hue = 213) {
  const hasIcon = /^data:image\/png;base64,[A-Za-z0-9+/=]+$/.test(app.icon || '');
  const branded = app.name?.toLowerCase() === 'spotify';
  const bare = hasIcon || branded;
  const style = bare
    ? ''
    : `style="background:linear-gradient(145deg,hsl(${hue} 64% 54%),hsl(${(hue + 25) % 360} 58% 37%))"`;
  const mark = hasIcon
    ? `<img src="${app.icon}" alt="">`
    : branded
      ? spotifyIcon
      : app.system
        ? icon('volume-2', 18)
        : esc(app.name?.charAt(0).toUpperCase());
  return `<span class="app-icon ${bare ? 'native-icon' : ''}" ${style}>${mark}${app.active ? '<i class="dot good"></i>' : ''}</span>`;
}
function masterVolume() {
  const out = active('mixer') && S.audio.out;
  if (out) return levelRow('out', 'Output', out);
  if (active('micMute') && S.audio.mic) return levelRow('mic', 'Microphone', S.audio.mic);
  return '';
}
function volumeMixer(island = false) {
  const apps = S.audio.apps || [];
  if (!apps.length)
    return (
      (island ? masterVolume() : '') +
      `<div class="card hint">${esc(S.audio.error || 'No active app audio.')}</div>`
    );
  const style = P.mixerStyle;
  const rows = apps
    .map((d) => {
      const pin = P.mixerPins.includes(d.name);
      const hue = Array.from(d.name).reduce((n, c) => (n * 33 + c.codePointAt(0)) % 360, 197);
      const desc = d.name + (d.sessions > 1 ? ' · ' + d.sessions + ' sessions' : '');
      const top = `<button class="app-mute ${d.mute ? 'is-muted' : ''}" ${action('mute', d.id, (d.mute ? 'Unmute ' : 'Mute ') + desc)} aria-pressed="${!!d.mute}" ${d.mute == null ? 'disabled' : ''}>${appAvatar(d, d.system ? 211 : hue)}${d.mute ? icon('volume-x', 13) : ''}</button>`;
      const controls = `<div class="row tight">
    <strong class="grow ellipsis" title="${attr(desc)}">${esc(d.name)}</strong>
    ${style === 'detailed' ? routeOutput(d) : ''}
    ${tool(pin ? 'pin-off' : 'pin', pin ? 'Unpin ' + d.name : 'Pin ' + d.name + ' to top', 'pinMixer', d.name, pin ? 'is-on' : '', 12)}</div>`;
      if (style === 'detailed')
        return `<div class="mixer-row" data-key="${attr(d.id)}">${top}<div>${controls}${levelRow(d.id, d.name, d, d.volume !== 100)}</div></div>`;
      const slider = range(
        d.name + ' volume',
        'volume:' + d.id,
        d.volume,
        0,
        100,
        1,
        'slider-glass',
        known(d.volume) ? '' : 'disabled'
      );
      return `<div class="mixer-row" data-key="${attr(d.id)}">${top}<div>${style === 'icons' ? '' : controls}<div class="level row">${slider}<output>${pct(d.volume)}</output></div></div></div>`;
    })
    .join('');
  return (
    (island ? `<div class="row live-master">${icon('speaker', 16, 'blue')}${masterVolume()}</div>` : '') +
    `<div class="card flush app-mixer mixer-${attr(style)}">${rows}</div>`
  );
}
function audioBlock(id, label, body, side = '') {
  const closed = P.soundFolded.includes(id);
  return `<section class="sound-block stack tight" data-key="${id}"><div class="row">
   <button class="sound-fold row grow" ${action('foldSound', id, (closed ? 'Expand ' : 'Collapse ') + label)} aria-expanded="${!closed}">${icon(closed ? 'chevron-right' : 'chevron-down', 13, 'muted')}<strong class="ellipsis">${esc(label)}</strong></button>${side}
 </div>${closed ? '' : body}</section>`;
}
function soundPage() {
  const mx = active('mixer'),
    mic = active('micMute'),
    sw = active('soundOutputSwitcher');
  const parts = {};
  if (active('music') && S.media.available)
    parts.player = audioBlock(
      'player',
      P.soundFolded.includes('player') ? S.media.title || 'Now playing' : 'Now playing',
      player(true),
      P.soundFolded.includes('player')
        ? tool(
            S.media.playing ? 'pause' : 'play',
            S.media.playing ? 'Pause' : 'Play',
            'media',
            'toggle',
            '',
            15,
            !S.media.can?.toggle
          )
        : tool('settings-2', 'Playback settings', 'settings', 'sound', '', 14)
    );
  if (mx || mic || sw) {
    const deviceRows = [
      mx || sw ? deviceRow('out', 'Output', 'mixer') : '',
      mic || sw ? deviceRow('mic', 'Microphone', 'micMute') : '',
    ]
      .filter(Boolean)
      .join('<hr>');
    const summary = P.soundFolded.includes('devices') ? masterVolume() : '';
    parts.devices = audioBlock(
      'devices',
      summary ? (mx && S.audio.out ? 'Output' : 'Input') : 'Devices',
      `<div class="card stack">${deviceRows}</div>`,
      summary
    );
  }
  if (mx)
    parts.apps = audioBlock(
      'apps',
      'Volume mixer',
      volumeMixer(),
      tool('external-link', 'Open per-app routing', 'launch', 'mixer', '', 13)
    );
  return (
    P.soundOrder.map((k) => parts[k]).join('') ||
    (active('music') ? player(true) : setupHelp('notchLiveEqualizer') || allOff('mixer'))
  );
}
function timerSeconds() {
  const t = S.timers;
  const elapsed = (t.elapsed || 0) + (t.running ? Math.max(now() - (t.received || now()), 0) : 0);
  return t.stopwatch
    ? Math.floor(elapsed)
    : Math.ceil(Math.max(0, (t.duration || P.timerMinutes * 60) - elapsed));
}
function timerControls() {
  const t = S.timers;
  const started = t.running || t.paused;
  return `<div class="card stack">
    ${segment('timer', t.stopwatch ? 'up' : 'down', [
      ['down', 'Timer'],
      ['up', 'Stopwatch'],
    ])}
    <div data-clock="timer" class="timer-main ${t.running ? 'ticking' : ''}">${clockTime(timerSeconds())}</div>
    ${
      !t.stopwatch && !started
        ? `<div class="row">${[15, 25, 50].map((n) => btn(n + ' min', 'presetTimer', n, 'grow s ' + (P.timerMinutes === n ? 'soft' : ''))).join('')}
      <label class="row tight"><input type="number" style="width:60px;padding:4px 6px" aria-label="Custom minutes" title="Minutes" min="1" max="1440" data-k="pref:timerMinutes" value="${P.timerMinutes}"></label></div>`
        : ''
    }
    ${started && !t.stopwatch ? `<div class="row" data-countdown>${meter((100 * timerSeconds()) / Math.max(1, t.duration))}</div>` : ''}
    <div class="row">${btn(t.running ? 'Pause' : t.paused ? 'Resume' : 'Start', 'timer', t.running ? 'pause' : 'start', 'grow primary', t.running ? 'pause' : 'play')}
    ${btn('Reset', 'timer', 'reset', 'grow', 'rotate-ccw', !started && !t.elapsed)}</div>
  </div>`;
}
function awakePage(showTimer = true) {
  let out = '';
  if (active('keepAwake')) {
    const t = S.timers;
    out = `<div class="card stack">
      <div class="row">${icon(t.awake ? 'sun' : 'moon', 22, 'blue')}<div class="grow"><h3>Keep awake</h3><p class="hint" data-awake>${awakeText()}</p></div>${toggle('awake', '', t.awake, 'Keep awake')}</div>
      <hr><div class="stack tight"><div class="pair" style="padding:0"><span class="grow">Duration</span>${select(
        'pref:awakeMinutes',
        'Keep awake for',
        P.awakeMinutes,
        [
          [0, 'Until turned off'],
          [15, '15 minutes'],
          [30, '30 minutes'],
          [60, '1 hour'],
          [120, '2 hours'],
          [240, '4 hours'],
          [480, '8 hours'],
        ]
      )}</div>
      <div class="pair" style="padding:2px 0"><span class="grow">Keep the display on</span>${toggle('toggle', 'keepScreen', P.keepScreen, 'Prevent display sleep', true)}</div></div>
    </div>`;
  }
  if (showTimer && active('notchTimer')) out += head('Focus') + timerControls();
  return out || allOff('keepAwake');
}
function awakeText() {
  if (!S.timers.awake) return 'Allow normal idle sleep';
  return S.timers.awakeLeft == null
    ? 'Active until turned off'
    : 'Time left · ' + clockTime(Math.max(0, S.timers.awakeLeft - (now() - S.timers.received)));
}
function paintClock() {
  if (ui.temp.today && app.querySelector('.calendar') && ui.temp.today !== dateKey(new Date())) schedulePaint();
  if (!P.installed) return;
  for (const el of document.querySelectorAll('[data-clock=timer]')) el.textContent = clockTime(timerSeconds());
  for (const el of document.querySelectorAll('[data-clock=local]'))
    el.textContent = new Date().toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
  for (const el of document.querySelectorAll('[data-awake]')) el.textContent = awakeText();
  document
    .querySelector('[data-countdown] .track')
    ?.style.setProperty('--fill', clamp((100 * timerSeconds()) / Math.max(1, S.timers.duration), 0, 100) + '%');
  const seek = document.querySelector('[data-k=seek]');
  if (seek && held !== seek && seek !== document.activeElement) {
    seek.value = playPos();
    seek.style.setProperty('--fill', clamp((playPos() / Math.max(1, S.media.duration)) * 100, 0, 100) + '%');
    const pos = document.querySelector('[data-pos]');
    if (pos) pos.textContent = clockTime(playPos(), false);
  }
}
