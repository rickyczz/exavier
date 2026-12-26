// SPDX-License-Identifier: GPL-3.0-or-later
function panelTabs(tabs, preview = false) {
  if (!tabs.length) return '';
  const labels = P.tabLabels,
    count = labels && tabs.length > 4 ? Math.ceil(tabs.length / 2) : tabs.length;
  return `<nav class="tabs ${labels ? 'labeled' : ''}" style="--n:${count}" aria-label="Panel sections">${tabs
    .map((id, i) => {
      const selected = (preview ? P.tab : ui.tab) === id,
        name = sections[id][0];
      return `<button class="tab ${selected ? 'is-on' : ''}" aria-pressed="${selected}" ${action(preview ? 'preferred' : 'tab', id, name + ' · Ctrl+' + (i + 1))}>${icon(sections[id][1], 16.5)}${labels ? `<span>${esc(name)}</span>` : ''}</button>`;
    })
    .join('')}</nav>`;
}
function panel() {
  const tabs = visibleTabs();
  if (!tabs.includes(ui.tab)) ui.tab = tabs[0] || '';
  const detail = features[ui.detail];
  if (detail && !installed(detail.id)) ui.detail = '';
  const page = ui.detail
    ? toolPage(ui.detail)
    : (
        {
          system: systemPage,
          mixer: soundPage,
          keepAwake: awakePage,
          network: networkPage,
          disk: diskPage,
          power: powerPage,
          utilities: utilitiesPage,
          controls: controlsPage,
        }[ui.tab] ||
        (() =>
          empty(
            'layout-grid',
            'Your panel is empty',
            'Choose which sections to show in Settings.',
            btn('Edit layout', 'settings', 'layout', 'primary')
          ))
      )();
  const name = ui.detail ? detail?.title || 'Tools' : sections[ui.tab]?.[0] || 'Panel';
  return `<div class="frame">
    <header>
      <div class="brand move ${P.showMark ? '' : 'plain'}" data-drag>
        <div class="edge">${active('commandBar') ? tool('search', 'Command bar', 'tool', 'commandBar') : tool('layout-grid', 'Panel layout', 'settings', 'layout')}</div>
        <div class="mark" aria-label="Exavier" title="Exavier · Drag to move">${P.showMark ? MARK : 'Exavier'}</div>
        <div class="edge">${tool(P.pinned ? 'pin-off' : 'pin', P.pinned ? 'Unpin panel' : 'Keep panel open', 'toggle', 'pinned', P.pinned ? 'is-on' : '', 14)}${tool('x', active('notch') && P.islandMode === 'minimized' ? 'Minimize to island · Esc' : 'Hide panel · Esc', 'hide', '', '', 15)}</div>
      </div>
      ${P.bottomTabs ? '' : panelTabs(tabs)}
    </header>
    <div class="scroll" tabindex="-1"><div class="content-inner enter">
      <div class="page-head">${ui.detail ? tool('arrow-left', 'Back', 'back') : ''}${head(name)}
        ${tool('sliders-horizontal', 'Customize ' + name, 'settings', ui.detail || { system: 'monitor', mixer: 'sound', keepAwake: 'energy', power: 'energy', controls: 'windows', network: 'monitor', disk: 'monitor', utilities: 'utilities' }[ui.tab] || 'layout', '', 14)}
      </div>
      ${page}
    </div></div>
    ${P.bottomTabs ? panelTabs(tabs) : ''}
    <footer class="footer"><button ${action('settings', 'features')}>${icon('settings', 14)}Settings</button><button ${action('quit')}>${icon('power', 14)}Quit</button></footer>
  </div>`;
}
function pair(label, value, i = '') {
  return `<div class="pair">${i ? icon(i, 15) : ''}<span class="grow muted">${esc(label)}</span><span class="value">${esc(value)}</span></div>`;
}
const stat = (title, value, i = '', cls = '') =>
  `<div class="statbox"><span class="row">${i ? icon(i, 13) : ''}${esc(title)}</span><strong class="num ${cls}">${esc(value)}</strong></div>`;
const offState = (id) =>
  empty(
    features[id].icon,
    features[id].title + ' is off',
    'Your preferences are still here.',
    btn('Turn on', 'enable', id, 'primary')
  );
const allOff = (section) =>
  empty(
    'power',
    'These features are off',
    'Choose which ones should be active.',
    btn('Manage features', 'settings', 'features', 'primary')
  );
function chart(key, color = 'var(--accent)', large = false, adaptive = false) {
  const data = (S.history[key] || []).slice(-72);
  const peak = adaptive ? Math.max(1, ...data) * 1.08 : 100;
  const points = data.map((n, i) => [
    ((72 - data.length + i) * 300) / 71,
    Math.max(1, 34 - 32 * clamp(n / peak, 0, 1)),
  ]);
  const line = points.map(([x, y]) => x.toFixed(1) + ',' + y.toFixed(1)).join(' ');
  const id = 'g-' + key;
  return `<div aria-hidden="true" class="chart ${large ? 'large' : ''}"><svg viewBox="0 0 300 35" preserveAspectRatio="none">
    <defs><linearGradient id="${id}" x2="0" y2="1"><stop offset="0" stop-color="${color}" stop-opacity=".2"/><stop offset="1" stop-color="${color}" stop-opacity=".015"/></linearGradient></defs>
    ${points.length >= 2 ? `<polygon points="${points[0][0].toFixed(1)},35 ${line} 300,35" fill="url(#${id})"/><polyline vector-effect="non-scaling-stroke" points="${line}" fill="none" stroke="${color}" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.6"/>` : ''}
  </svg>${data.length < 2 ? '<span class="waiting">Collecting samples…</span>' : ''}</div>`;
}
function processList(key) {
  const rows = S.stats[key] || [];
  return rows.length
    ? `<div class="stack tight metric-info">${rows.map(([name, n]) => `<div class="row"><span class="grow ellipsis" title="${attr(name)}">${esc(name)}</span><span class="num muted">${key === 'ramApps' ? bytes(n) : fmt(n, 1) + '%'}</span></div>`).join('')}</div>`
    : '';
}
function fold(id) {
  return icon(ui.expanded.has(id) ? 'chevron-down' : 'chevron-right', 13);
}
function systemPage() {
  const s = S.stats,
    showCpu = active('monitorCPU'),
    showGpu = active('monitorGPU'),
    showRam = active('monitorMemory');
  const power = s.power || {};
  const metrics = [
    showCpu && ['cpu', 'CPU', s.cpu, 'var(--accent)', true],
    showGpu && ['gpu', 'GPU', s.gpu, 'var(--aqua)', false],
    active('monitorPower') &&
      known(power.battery) && ['battery', 'Battery', power.battery, 'var(--green)', false],
  ].filter(Boolean);
  const devices =
    setupHelp('alerts') +
    (active('connectedDevices')
      ? `<div class="card flush">${item('cable', 'Connected devices', 'Displays, audio, input devices and storage.', 'tool', 'connectedDevices')}</div>`
      : '');
  if (!showCpu && !showRam && !showGpu) return devices || allOff('system');
  const memory =
    s.memory >= 90
      ? ['High', 'var(--red)']
      : s.memory >= 78
        ? ['Elevated', 'var(--orange)']
        : ['Normal', 'var(--green)'];
  const tiles = [
    showCpu && stat('Cores', s.cores || '—', 'cpu'),
    showCpu && stat('Threads', s.threads || '—', 'activity'),
    showCpu && stat('Clock', s.frequency ? fmt(s.frequency / 1000, 2) + ' GHz' : '—', 'gauge'),
  ].filter(Boolean);
  const parts = [
    tiles.length &&
      `<div class="stack tight"><h3 class="muted">Processor</h3><div class="grid3">${tiles.join('')}</div>${s.chip ? `<div class="tiny ellipsis" title="${attr(s.chip)}">${esc(s.chip)}</div>` : ''}</div>`,
    metrics.length &&
      `<div class="stack tight"><h3 class="muted">Hardware usage</h3><div>${metrics
        .map(
          ([key, label, n, color, expand]) => `<div class="metric">
      <${expand ? 'button' : 'div'} class="metric-row" ${expand ? action('expand', key) : ''}><span class="key">${expand ? fold(key) : icon(key === 'battery' ? 'battery' : 'monitor', 13)}${label}</span>
      ${meter(n, color)}<span class="value">${pct(n)}</span></${expand ? 'button' : 'div'}>
      ${key === 'gpu' && !known(n) ? '<div class="tiny">Waiting for Windows GPU counters</div>' : chart(key, color)}
      ${expand && ui.expanded.has(key) ? `<div class="metric-info stack tight"><span class="muted">Logical processors</span><div class="usage-grid">${(s.logical || []).map((v, i) => `<i title="CPU ${i} · ${pct(v)}" style="--value:${clamp(v, 0, 100)}%"></i>`).join('')}</div></div>` : ''}
      </div>`
        )
        .join('')}</div>
      ${showCpu ? `<button class="metric-row" ${action('expand', 'cpuApps')}>${fold('cpuApps')}Apps using the most CPU</button>${ui.expanded.has('cpuApps') ? processList('cpuApps') : ''}` : ''}</div>`,
    showRam &&
      `<div class="stack tight"><div class="row between"><h3 class="muted">Memory</h3><span class="num muted">${pct(s.memory)}</span></div>
      <button class="metric-row wrap" ${action('expand', 'ramApps')}><span class="row tight">${fold('ramApps')}Pressure</span>
        ${known(s.memory) ? `<span class="tag" style="color:${memory[1]};background:color-mix(in srgb,${memory[1]} 13%,transparent)"><i class="dot lit"></i>${memory[0]}</span>` : ''}
        <span class="grow" style="flex-basis:auto;text-align:right;font-size:.94em">${bytes(s.used, 2)} / ${bytes(s.total, 0)}</span></button>
        ${chart('memory', 'var(--mint)')}${ui.expanded.has('ramApps') ? processList('ramApps') + pair('Swap used', bytes(s.swap)) : ''}</div>`,
    `<div class="row muted">${icon('clock', 13)}<span class="grow">Up for ${known(s.uptime) ? duration(s.uptime) : '—'}</span>${tool('external-link', 'Open Task Manager', 'launch', 'taskmgr', '', 13)}</div>`,
  ].filter(Boolean);
  return `<div class="card stack metric-card">${parts.join('<hr>')}</div>` + devices;
}
function networkPage() {
  if (!active('monitorNetwork')) return offState('monitorNetwork');
  const net = S.stats.network || {};
  return `<div class="stack card metric-card">${[
    ['down', 'Download', 'arrow-down', 'var(--aqua)'],
    ['up', 'Upload', 'arrow-up', 'var(--accent)'],
  ]
    .map(
      ([k, name, i, c]) =>
        `<div class="stack tight"><div class="row">${icon(i, 15)}<b class="grow muted">${name}</b><strong class="num">${bytes(net[k])}/s</strong></div>${chart(k, c, true, true)}</div>`
    )
    .join('<hr>')}
  <hr><div class="row"><h3 class="grow muted">This session</h3>${tool('rotate-ccw', 'Reset session totals', 'netReset')}</div>
  <div class="grid2">${stat('Received', bytes(net.received), 'arrow-down') + stat('Sent', bytes(net.sent), 'arrow-up')}</div></div>
  ${btn('Network settings', 'launch', 'network', 'wide', 'external-link')}`;
}
function diskPage() {
  if (!active('monitorDisk')) return offState('monitorDisk');
  const disks = S.stats.disks || [];
  return `${
    disks
      .map(
        (
          d,
          i
        ) => `<div class="card stack"><div class="row">${icon('hard-drive', 20, 'blue')}<div class="grow"><h3 class="ellipsis">${esc(d.name || 'Local disk')} (${esc(d.mount)})</h3><p class="hint">${esc(d.type)}${d.removable ? ' · Removable' : ''}</p></div>${tool('folder-open', 'Open volume', 'volume', i)}</div>
    <div class="stack tight"><div class="row between"><span class="muted">${bytes(d.total - d.free)} used</span><span>${bytes(d.total, 0)}</span></div><div class="row">${meter(100 - (100 * d.free) / d.total, d.free / d.total < 0.1 ? 'var(--orange)' : 'var(--accent)')}</div>
    <span class="tiny">${bytes(d.free)} available</span></div></div>`
      )
      .join('') || empty('hard-drive', 'Checking drives…')
  }
    <div class="card flush list">${item('hard-drive', 'Storage settings', 'Space and cleanup recommendations', 'launch', 'storage')}${active('cleaner') ? item('sparkles', 'Storage cleanup', '', 'tool', 'cleaner') : ''}</div>`;
}
function powerPage() {
  const p = S.stats.power || {};
  return (
    (active('monitorPower')
      ? `<div class="card stack"><div class="row">${icon(p.charging ? 'battery-charging' : known(p.battery) ? 'battery' : 'zap', 25, 'blue')}<div class="grow"><h2>${known(p.battery) ? pct(p.battery) : p.ac ? 'Plugged in' : 'Power status'}</h2><div class="hint">${p.charging ? 'Charging' : p.ac ? 'AC power' : p.ac === false ? 'On battery' : 'Unavailable'}</div></div></div>
    ${known(p.battery) ? `<div class="row">${meter(p.battery, p.battery < 20 ? 'var(--orange)' : 'var(--green)')}</div>${chart('battery', 'var(--green)')}` : '<p class="hint">Windows reports no battery reading on this device.</p>'}
    <div class="list">${pair('Energy saver', p.saver ? 'On' : 'Off', 'battery')}${known(p.seconds) ? pair('Estimated time left', duration(p.seconds), 'clock') : ''}${pair('Uptime', duration(S.stats.uptime), 'clock')}</div>
    ${btn('Power & battery settings', 'launch', 'power', '', 'external-link')}</div>`
      : '') +
      (active('notchAccessories')
        ? `<div class="card flush">${item('headphones', 'Bluetooth accessories', 'Connections and battery levels.', 'tool', 'notchAccessories')}</div>`
        : '') +
      (active('brightness')
        ? `<div class="card flush">${item('sun', 'Displays', 'Monitor brightness and scaling', 'tool', 'brightness')}</div>`
        : '') || allOff('power')
  );
}
