// SPDX-License-Identifier: GPL-3.0-or-later
const utilityOrder = [
  'quickLauncher',
  'commandBar',
  'radialMenu',
  'notch',
  'notchAgents',
  'scratchpad',
  'teleprompter',
  'shelf',
  'clipboardHistory',
  'textSnippets',
  'pastePlain',
  'windowLayout',
  'switcher',
  'quickToggles',
  'screenshot',
  'screenOCR',
  'screenRecorder',
  'colorPicker',
  'fileConverter',
  'mediaTools',
  'videoTools',
  'notchCalendar',
  'notchDownloads',
  'notchAccessories',
  'connectedDevices',
  'notchGestures',
  'notchLiveEqualizer',
  'urlCleaner',
  'cleaner',
  'uninstaller',
  'appUpdates',
  'quitApps',
];
function orderedUtilities() {
  return [...new Set([...(P.utilityOrder || []), ...utilityOrder])].filter((id) => utilityOrder.includes(id));
}
function utilitiesPage() {
  const rows = orderedUtilities().filter((id) => installed(id) && !P.hideTools.includes(id));
  if (!rows.length)
    return empty(
      'wrench',
      'No visible utilities',
      'Choose tools to show here.',
      btn('Choose tools', 'settings', 'utilities', 'primary')
    );
  return rows
    .map((id) => {
      const f = features[id];
      const key =
        id === 'quickLauncher'
          ? P.quickShortcut
          : id === 'commandBar'
            ? P.searchShortcut
            : id === 'radialMenu'
              ? P.radialShortcut
              : '';
      return `<div class="card flush">${item(f.icon, f.title, P.compact ? '' : f.desc, 'tool', id, (!active(id) ? '<span class="tag">Off</span>' : key ? `<kbd>${esc(key.replaceAll('Ctrl+', '⌃').replaceAll('Alt+', 'Alt '))}</kbd>` : '') + icon('chevron-right', 14))}</div>`;
    })
    .join('');
}
function controlsPage() {
  const groups = [
    ['Windows', ['switcher', 'windowLayout', 'quitApps']],
    ['Mouse & keyboard', ['focusMouse', 'scrollSpeed', 'mouseAcceleration', 'textSnippets']],
    ['Files', ['clipboardHistory', 'pastePlain', 'autoClear', 'shelf', 'urlCleaner']],
    ['Sound', ['mixer', 'soundOutputSwitcher', 'audioPriority', 'micMute', 'music']],
    [
      'Dynamic Island',
      [
        'notch',
        'notchAgents',
        'notchTimer',
        'notchCalendar',
        'notchDownloads',
        'notchGestures',
        'notchLiveEqualizer',
        'notchAccessories',
      ],
    ],
  ];
  return (
    groups
      .map(([name, ids], j) => {
        const rows = ids.filter(installed);
        if (!rows.length) return '';
        const id = 'controls-' + j;
        const open = ui.expanded.has(id) !== (j === 0);
        return `<button class="group-trigger" aria-expanded="${open}" ${action('expand', id)}><span>${icon(open ? 'chevron-down' : 'chevron-right', 13)}${esc(name)}</span><span class="blue">${rows.filter(active).length}/${rows.length}</span></button>
    ${
      open
        ? rows
            .map((id) => {
              const f = features[id];
              return `<div class="card flush control"><div class="item">${icon(f.icon, 19)}<button class="grow" style="display:block;text-align:left" ${action('tool', id)}><strong>${esc(f.title)}</strong>${P.compact ? '' : `<span class="hint">${esc(f.desc)}</span>`}</button>${toggle('enable', id, active(id), f.title)}</div></div>`;
            })
            .join('')
        : ''
    }`;
      })
      .join('') + btn('Manage features', 'settings', 'features', 'wide', 'layout-grid')
  );
}
const launchRows = (items) =>
  `<div class="card flush list">${items.map(([key, i, title, desc]) => item(i, title, desc, 'launch', key, icon('external-link', 13))).join('')}</div>`;
const directLaunch = { screenshot: 'capture', pastePlain: 'plain' };
function toolPage(id) {
  if (!active(id)) return offState(id);
  if (requiredTools(id)) return setupHelp(id);
  switch (id) {
    case 'radialMenu':
      return empty(
        'circle-dot',
        'Radial menu',
        'Open your first eight active favorites around the pointer.',
        btn('Open menu', 'tool', 'radialMenu', 'primary') + btn('Edit favorites', 'settings', 'utilities')
      );
    case 'quickToggles':
      return launchRows([
        ['network', 'wifi', 'Wi-Fi & network'],
        ['bluetooth', 'bluetooth', 'Bluetooth'],
        ['sound', 'speaker', 'Sound'],
        ['display', 'monitor', 'Display'],
        ['theme', 'palette', 'Personalization'],
        ['notifications', 'bell', 'Notifications'],
        ['taskView', 'panels-top-left', 'Task View'],
        ['desktop', 'monitor', 'Show desktop'],
      ]);
    case 'cleaner':
      return launchRows([
        ['temp', 'trash-2', 'Temporary files', 'Review files before removing them in Windows.'],
        ['storage', 'hard-drive', 'Storage Sense', 'Configure automatic cleanup.'],
        ['cleanup', 'sparkles', 'Disk Cleanup', 'Review categories for a selected drive.'],
      ]);
    case 'uninstaller':
      return installedApps();
    case 'appUpdates':
      return launchRows([
        ['store', 'package', 'Microsoft Store library', 'Review updates to Store apps.'],
        ['updates', 'refresh-cw', 'Windows Update', 'Check for available system updates.'],
      ]);
    case 'screenRecorder':
      return `<div class="card stack"><div class="row">${icon('video', 20, 'blue')}<h2>Record a region</h2></div>
      <p class="hint">Choose a screen area in Windows Snipping Tool and press Start. Select Stop to review and save the recording.</p>
      ${btn('Select recording area', 'launch', 'record', 'primary', 'scan') + btn('Open Snipping Tool', 'launch', 'snip', '', 'external-link')}
      <p class="tiny">Requires a version of Snipping Tool that supports video and the Win + Shift + R shortcut.</p></div>`;
    case 'screenOCR':
      return textRecognition();
    case 'screenshot':
      return launchRows([
        ['capture', 'scan', 'Capture an area', 'Opens the Windows snipping overlay.'],
        ['snip', 'scissors', 'Snipping Tool', 'Edit, annotate or record with Snipping Tool.'],
      ]);
    case 'pastePlain':
      return empty(
        'clipboard-paste',
        'Paste as plain text',
        'Paste clipboard text into the last focused window.',
        btn('Paste', 'launch', 'plain', 'primary')
      );
    case 'notch':
      return `<div class="card flush list">${item('panel-top', 'Show Dynamic Island', 'Open the floating strip.', 'showIsland')}${item('settings-2', 'Customize', 'Display, position, width and sections.', 'settings', 'island')}</div>`;
    case 'notchCalendar':
      return calendar();
    case 'notchAccessories':
      return wirelessAccessories();
    case 'connectedDevices':
      return connectedDevices();
    case 'notchGestures':
      return `<div class="card stack"><h3>Island gestures</h3>
      ${pair('Open the island', 'Scroll down', 'arrow-down') + pair('Collapse on the tab strip', 'Scroll up', 'arrow-up') + pair('Switch sections', 'Swipe sideways', 'arrow-right') + pair('Change track while compact', 'Swipe sideways', 'skip-forward')}
      <p class="hint">Use Shift with the scroll wheel for horizontal movement. The body of an open section scrolls normally.</p>
      ${btn('Island settings', 'settings', 'island')}</div>`;
    case 'notchLiveEqualizer':
      return empty(
        'audio-lines',
        'Live output meter',
        'While music is playing, the compact island follows the peak level of the default output. No sound is recorded.',
        btn('Island settings', 'settings', 'island')
      );

    case 'notchDownloads':
      return downloads();
    case 'notchTimer':
      return timerControls();
    case 'notchAgents':
      return usageView();
    case 'music':
      return player();
    case 'quitApps':
    case 'switcher':
    case 'windowLayout':
      return windowTools(id);
    case 'textSnippets':
      return snippets();
    case 'scratchpad':
      return notebook();
    case 'teleprompter':
      return teleprompter();
    case 'urlCleaner':
      return cleanLink();
    case 'clipboardHistory':
      return clipboardView();
    case 'shelf':
      return shelfView();
    case 'colorPicker':
      return colorPicker();
    case 'fileConverter':
      return converterPage();
    case 'mediaTools':
      return imageTools();
    case 'videoTools':
      return videoTools();
    case 'brightness':
      return displayTools();
    case 'mouseAcceleration':
    case 'scrollSpeed':
    case 'focusMouse':
      return mouseTools();
    case 'audioPriority':
      return `<div class="card list">${item('list-checks', 'Device priority', P.outputPriority.length + ' outputs · ' + P.inputPriority.length + ' inputs', 'settings', 'sound')}</div>`;
    case 'autoClear':
      return `<div class="card list">${prefRange('Clear after', 'clearMinutes', 1, 120, 1, ' min')}</div>`;
    default: {
      const section = features[id]?.section;
      if (section === 'mixer') return soundPage();
      if (section === 'keepAwake') return awakePage();
      if (section === 'system') return systemPage();
      if (section === 'power') return powerPage();
      if (section === 'network') return networkPage();
      if (section === 'disk') return diskPage();
      return `<div class="card flush list">${item('settings', 'Feature settings', features[id].desc, 'settings', id)}</div>`;
    }
  }
}

function windowTools(id) {
  const layout = id === 'windowLayout',
    closing = id === 'quitApps';
  const count = Math.max(S.displays.length, ...S.windows.map((w) => w.display || 0));
  if (Number(ui.windowDisplay) > count) ui.windowDisplay = 'all';
  const windows = S.windows.filter(
    (w) =>
      (ui.windowDisplay === 'all' || String(w.display) === ui.windowDisplay) &&
      (w.title + ' ' + (w.app || '')).toLowerCase().includes(ui.windowFilter.toLowerCase())
  );
  const selected = windows.find((w) => w.id === ui.layout) || windows[0];
  const filter =
    count > 1
      ? select('windowDisplay', 'Filter by display', ui.windowDisplay, [
          ['all', 'All displays'],
          ...Array.from({ length: count }, (_, i) => [String(i + 1), 'Display ' + (i + 1)]),
        ])
      : '';
  const thumbs =
    id === 'switcher'
      ? `<div class="row"><span class="hint">Live previews</span>${toggle('toggle', 'livePreviews', P.livePreviews, 'Show live previews on hover or keyboard focus', true)}</div>`
      : '';
  const bar =
    `<div class="row">${search('windowFilter', 'Search open windows', ui.windowFilter)}${tool('refresh-cw', 'Refresh windows', 'windows')}</div>` +
    (filter || thumbs
      ? `<div class="row window-filters">${filter || `<span class="hint">${windows.length} ${windows.length === 1 ? 'window' : 'windows'}</span>`}${thumbs}</div>`
      : '');
  if (!windows.length)
    return bar + empty('app-window', 'No matching windows', 'Open another app or change the search.');
  if (!layout)
    return (
      bar +
      `<div class="card flush list">${windows
        .map(
          (
            w
          ) => `<div class="item" data-key="window-${attr(w.id)}" ${!closing && P.livePreviews && !w.minimized ? 'data-window-preview="' + attr(w.id) + '"' : ''}>
    ${w.icon ? appAvatar({ ...w, name: w.app }) : icon('app-window', 17)}<button class="grow" style="display:block;text-align:left" ${action('window', (closing ? 'close' : 'activate') + ':' + w.id, w.title)}><strong class="clamp">${esc(w.title)}</strong><span class="hint ellipsis">${w.app ? esc(w.app) + ' · ' : ''}Display ${w.display}${w.minimized ? ' · Minimized' : ''}</span></button>
    ${closing ? tool('x', 'Close window', 'window', 'close:' + w.id) : tool(w.minimized ? 'maximize-2' : 'minus', w.minimized ? 'Restore' : 'Minimize', 'window', (w.minimized ? 'restore' : 'minimize') + ':' + w.id)}
    ${!closing && !w.minimized ? tool(w.maximized ? 'minimize' : 'maximize', w.maximized ? 'Restore size' : 'Maximize', 'window', (w.maximized ? 'restore' : 'maximize') + ':' + w.id) : ''}
    ${!closing && active('windowLayout') ? tool('panels-left-bottom', 'Arrange window', 'arrange', w.id) : ''}</div>`
        )
        .join('')}</div>`
    );
  const tiles = [
    ['left', 'Left', 0, 0, 3, 6],
    ['right', 'Right', 3, 0, 3, 6],
    ['top', 'Top', 0, 0, 6, 3],
    ['bottom', 'Bottom', 0, 3, 6, 3],
    ['tl', 'Top left', 0, 0, 3, 3],
    ['tr', 'Top right', 3, 0, 3, 3],
    ['bl', 'Lower left', 0, 3, 3, 3],
    ['br', 'Lower right', 3, 3, 3, 3],
    ['first', 'First ⅓', 0, 0, 2, 6],
    ['second', 'Middle ⅓', 2, 0, 2, 6],
    ['third', 'Last ⅓', 4, 0, 2, 6],
    ['twoLeft', 'Left ⅔', 0, 0, 4, 6],
    ['twoRight', 'Right ⅔', 2, 0, 4, 6],
    ['center', 'Center', 1, 1, 4, 4],
    ['fill', 'Fill', 0, 0, 6, 6],
    ...Array.from({ length: 6 }, (_, i) => [
      'six' + (i + 1),
      ['Top left ⅙', 'Top mid ⅙', 'Top right ⅙', 'Left ⅙', 'Middle ⅙', 'Right ⅙'][i],
      (i % 3) * 2,
      Math.floor(i / 3) * 3,
      2,
      3,
    ]),
  ];
  return (
    bar +
    select(
      'layout',
      'Selected window',
      selected.id,
      windows.map((w) => [w.id, w.title])
    ) +
    `<div class="grid-layout">${tiles.map(([key, name, x, y, w, h]) => `<button ${action('window', key + ':' + selected.id, name)}><span class="layout-preview"><i style="left:${(x * 100) / 6}%;top:${(y * 100) / 6}%;width:${(w * 100) / 6}%;height:${(h * 100) / 6}%"></i></span>${name}</button>`).join('')}</div>
    <div class="row">${btn('Undo layout', 'window', 'undo:' + selected.id, 'grow', 'undo', !selected.canUndo)}
      ${btn('Next display', 'window', 'next:' + selected.id, 'grow', 'monitor', S.displays.length < 2)}</div>
    <p class="hint">The target app may enforce a minimum window size. Undo restores its position before the first snap.</p>`
  );
}
function mouseTools() {
  const d = S.device || {};
  return `<div class="card list">${
    active('scrollSpeed')
      ? prefRow(
          'Scroll speed',
          'Lines per mouse wheel notch',
          select(
            'scrollLines',
            'Scroll speed',
            d.lines || 3,
            [1, 2, 3, 4, 5, 6, 8, 10, 12, 15, 20, 30].map((n) => [n, n + ' lines'])
          )
        )
      : ''
  }
    ${active('mouseAcceleration') ? prefRow('Enhance pointer precision', '', toggle('acceleration', '', !!d.acceleration, 'Enhance pointer precision')) : ''}
    ${active('focusMouse') ? prefRange('Focus delay', 'focusDelay', 200, 2000, 100, ' ms') : ''}</div>
    <p class="hint">Scroll and pointer settings are restored when Exavier closes or you turn the feature off.</p>${btn('Mouse settings', 'launch', 'input', '', 'external-link')}`;
}
function displayTools() {
  return `${
    (S.brightness || [])
      .map(
        (
          d,
          i
        ) => `<div class="stack tight card"><div class="row">${icon('monitor', 16, 'blue')}<div class="grow"><b>Display ${d.display}</b><div class="hint ellipsis">${esc(d.name)}</div></div></div>
    ${known(d.value) ? `<div class="row">${icon('sun', 15)}${range('Brightness', 'brightness:' + i, d.value)}<output data-unit="%">${pct(d.value)}</output></div>` : '<p class="hint">This display does not report hardware brightness.</p>'}</div>`
      )
      .join('') ||
    '<div class="card hint">Hardware brightness requires a compatible DDC/CI monitor. Built-in displays may use Windows Settings.</div>'
  }
  ${btn('Display settings', 'launch', 'display', '', 'external-link')}${btn('Scan displays', 'displays', '', '', 'refresh-cw')}`;
}
function dateKey(d) {
  return [
    d.getFullYear(),
    String(d.getMonth() + 1).padStart(2, '0'),
    String(d.getDate()).padStart(2, '0'),
  ].join('-');
}
function monthRows(d) {
  const calendar = S.calendar;
  if (!active('notchCalendar') || !calendar?.last) return null;
  const name = dateKey(d).slice(0, 7);
  const request = calendar.revision + '-' + name;
  if (ui.temp.calendarRequest !== request) {
    ui.temp.calendarRequest = request;
    send('calendarMonth', { year: d.getFullYear(), month: d.getMonth() + 1 });
  }
  const rows = ui.temp.calendarData;
  return rows?.key === name && rows.revision === calendar.revision ? rows : null;
}
function agendaLine(item, key) {
  const timing = !item.time
    ? 'All day'
    : key !== item.start
      ? 'Continues'
      : item.time + (item.until && key === item.end ? ' – ' + item.until : '');
  return `<div class="agenda-event"><div class="tiny num">${esc(timing)}</div><strong>${esc(item.title)}</strong>${item.location ? `<div class="hint">${esc(item.location)}</div>` : ''}</div>`;
}
function calendar() {
  const now = new Date(),
    today = dateKey(now),
    d = new Date(now.getFullYear(), now.getMonth() + ui.dayOffset, 1);
  ui.temp.today = today;
  const start = new Date(d);
  start.setDate(1 - ((d.getDay() + 6) % 7));
  const selected = ui.temp.selectedDay?.startsWith(dateKey(d).slice(0, 7))
    ? ui.temp.selectedDay
    : ui.dayOffset
      ? dateKey(d)
      : today;
  const data = monthRows(d),
    c = S.calendar || {};
  const forDay = (key) => (data?.items || []).filter((item) => item.start <= key && item.end >= key);
  const selectedRows = forDay(selected);
  const label = new Date(selected + 'T12:00:00').toLocaleDateString(undefined, {
    weekday: 'short',
    month: 'short',
    day: 'numeric',
  });
  const body = data?.outside
    ? 'Outside the synced date range.'
    : !data
      ? 'Reading events…'
      : selectedRows.length
        ? ''
        : 'No events';
  return `<div class="card stack calendar">
  <div class="row between">${tool('chevron-left', 'Previous month', 'month', '-1')}
  <strong>${esc(d.toLocaleString(undefined, { month: 'long', year: 'numeric' }))}</strong>${tool('chevron-right', 'Next month', 'month', '1')}</div>
  <div class="week">${['M', 'T', 'W', 'T', 'F', 'S', 'S'].map((s) => `<b>${s}</b>`).join('')}
  ${Array.from({ length: 42 }, (_, i) => {
    const dt = new Date(start);
    dt.setDate(dt.getDate() + i);
    const key = dateKey(dt),
      count = forDay(key).length;
    return `<button ${action('selectDay', key, dt.toLocaleDateString() + (count ? ' · ' + count + ' events' : ''))} aria-pressed="${key === selected}" class="${key === today ? 'today' : dt.getMonth() !== d.getMonth() ? 'other' : ''} ${count ? 'has-events' : ''}">${dt.getDate()}</button>`;
  }).join('')}</div>
  <hr><div class="row"><b class="grow">${esc(label)}</b>${btn('Today', 'month', '0', 's')}${tool('settings-2', 'Calendar settings', 'settings', 'calendar')}</div>
  ${
    c.last
      ? `<div class="stack tight agenda">
   ${body ? `<p class="hint">${body}</p>` : selectedRows.map((row) => agendaLine(row, selected)).join('')}
   ${data?.limited ? '<span class="hint">Showing the first 600 events for this month.</span>' : ''}</div>`
      : ''
  }
  <div class="row between hint"><span class="ellipsis">${esc(c.error ? 'Refresh failed' : c.busy ? 'Refreshing…' : c.provider || 'Local time')}</span><span data-clock="local" class="num muted"></span></div>
 </div>`;
}
function downloads() {
  return `<div class="row">${btn('Downloads folder', 'launch', 'downloads', 'grow', 'folder-open')}${tool('refresh-cw', 'Refresh', 'downloads')}</div>
    ${S.downloads.length ? `<div class="card flush list">${S.downloads.map((d, i) => `<button class="item" ${action('reveal', i, 'Show in Explorer')} >${icon('file', 16)}<div class="grow"><h3 class="ellipsis">${esc(d.name)}</h3><span class="hint">${bytes(d.size)} · ${relative(d.time)}</span></div>${icon('folder-open', 14, 'muted')}</button>`).join('')}</div>` : empty('download', 'No recent downloads', 'Refresh to check your Downloads folder.')}`;
}
function clipboardView() {
  const q = ui.query.toLowerCase();
  const rows = S.clipboard.map((c, i) => ({ ...c, i })).filter((c) => c.text.toLowerCase().includes(q));
  return `<div class="row">${search('query', 'Search copied text', ui.query)}${tool('trash-2', 'Clear history', 'clip', 'clear')}</div>
    ${
      rows.length
        ? `<div class="card flush list">${rows
            .map(
              ({ text, pin, i }) => `<div class="item">
    <button class="grow clamp" style="display:block;text-align:left" ${action('copyClip', i, 'Copy this text')}>${esc(text.slice(0, 200))}</button>
    ${tool('pin', pin ? 'Unpin' : 'Pin', 'clip', 'pin:' + i, pin ? 'is-on' : '', 14)}${tool('x', 'Forget this item', 'clip', 'delete:' + i, '', 14)}</div>`
            )
            .join('')}</div>`
        : empty(
            'clipboard-list',
            q ? 'No matches' : 'Ready for new copies',
            'Text stays in memory until you clear it, turn off history or quit.'
          )
    }
    <p class="tiny">${S.clipboard.length} / ${P.clipboardLimit} items · Click an item to copy it.</p>`;
}
const tracking =
  /^(utm_.+|fbclid|gclid|dclid|msclkid|mc_cid|mc_eid|igshid|igsh|ttclid|twclid|yclid|gbraid|wbraid|_ga|_gl|srsltid|mkt_tok|vero_id|ref_src|ref_url|li_fat_id|irclickid|oly_anon_id|oly_enc_id|rb_clickid|wickedid|s_cid|sscid|epik|scid|campaign_id|soc_src|soc_trk)$/i;
function cleanURL(raw) {
  let u;
  try {
    u = new URL(raw.trim());
  } catch {
    return null;
  }
  if (!['http:', 'https:'].includes(u.protocol)) return null;
  let changed = 0;
  const value = raw.trim(),
    before = value.split('#')[0],
    hash = value.slice(before.length);
  const [base, ...rest] = before.split('?');
  const query = rest.join('?');
  if (!query) return { value, changed };
  const keep = query.split('&').filter((s) => {
    let k = s.split('=')[0];
    try {
      k = decodeURIComponent(k);
    } catch {}
    const skip =
      tracking.test(k) || (k === 'si' && /(^|\.)(youtube\.com|youtu\.be|spotify\.com)$/i.test(u.hostname));
    if (skip) changed++;
    return !skip;
  });
  return { value: base + (keep.length ? '?' + keep.join('&') : '') + hash, changed };
}
function cleanLink() {
  const raw = ui.temp.url || '',
    clean = cleanURL(raw);
  return `<div class="card stack">
    <textarea data-k="url" rows="3" placeholder="Paste a link here" aria-label="URL to clean" spellcheck="false">${esc(raw)}</textarea>
    <div class="row">${btn('Use clipboard', 'readClip', 'url', 'grow', 'clipboard')}${tool('x', 'Clear link', 'resetURL')}</div>
  </div>${
    clean
      ? `<div class="card stack"><div class="row good">${icon('check', 16)}${clean.changed} tracking parameter${clean.changed === 1 ? '' : 's'} removed</div>
    <p class="selectable">${esc(clean.value)}</p>${btn('Copy clean link', 'copy', clean.value, 'primary', 'copy')}</div>`
      : `<p class="hint">${raw ? 'Enter an http or https link.' : 'Link cleanup runs on your PC. The page is never opened.'}</p>`
  }`;
}
function shelfView() {
  const files = S.shelf.filter((x) => x.file).length;
  return `<div class="row">${btn('Add file…', 'shelf', 'pick', 'grow', 'file-plus')}${btn('From clipboard', 'readClip', 'shelf', 'grow', 'clipboard')}</div>
    <div class="drop-target" data-shelf-drop>${icon('layers', 20, 'blue')}<b>Drop files, text or links here</b>
    <span class="hint">${S.shelf.length} of 60 items · Stored until you quit</span></div>
    ${
      S.shelf.length
        ? `<div class="card flush list">${S.shelf
            .map(
              (x, i) => `<div class="item">
        ${icon(x.file ? 'file' : 'type', 16)}<button class="grow clamp" style="display:block;text-align:left" ${action('shelf', (x.file ? 'reveal:' : 'copy:') + i, x.file ? 'Show in Explorer' : 'Copy')}>${esc(x.label.slice(0, 180))}</button>
        ${x.file ? tool('files', 'Copy file', 'shelf', 'file:' + i) : ''}${tool('copy', x.file ? 'Copy file path' : 'Copy', 'shelf', 'copy:' + i)}${tool('x', 'Remove reference', 'shelf', 'remove:' + i, '', 14)}
      </div>`
            )
            .join('')}</div>
      <div class="row wrap">${files > 1 ? btn('Copy ' + files + ' files', 'shelf', 'files', 'grow', 'files') : ''}${btn('Clear shelf', 'shelf', 'clear', 'subtle grow')}</div>`
        : ''
    }
      <p class="hint">Copy files to paste in Explorer, or select a name to reveal it. Clearing the shelf leaves originals untouched.</p>`;
}
function renderMarkdown(s) {
  return esc(s)
    .replace(/^### (.*)$/gm, '<h3>$1</h3>')
    .replace(/^## (.*)$/gm, '<h2>$1</h2>')
    .replace(/^# (.*)$/gm, '<h1>$1</h1>')
    .replace(/\*\*([^*\n]+)\*\*/g, '<b>$1</b>')
    .replace(/(?:^|\s)\*([^*\n]+)\*/g, ' <i>$1</i>')
    .replace(/\x60([^\x60\n]+)\x60/g, '<code>$1</code>')
    .replace(/^- /gm, '• ');
}
function saveLib(id, value) {
  S.lib[id] = value;
  send('library', { id, value });
}
function noteList() {
  return S.lib.notes.length ? S.lib.notes : [{ title: '', text: '' }];
}
function notebook() {
  const list = noteList();
  ui.note = Math.min(ui.note, list.length - 1);
  const note = list[ui.note];
  return `<div class="row">${select(
    'note',
    'Current note',
    ui.note,
    list.map((n, i) => [i, n.title || 'Note ' + (i + 1)]),
    'grow'
  )}
    ${tool('plus', 'New note', 'newNote') + tool('trash-2', 'Delete note', 'deleteNote')}</div>
    <div data-key="note-${ui.note}" class="card stack tight"><input aria-label="Note title" data-k="noteTitle" maxlength="120" placeholder="Untitled" value="${attr(note.title)}">
    ${ui.sub === 'preview' ? `<article class="note-preview selectable">${renderMarkdown(note.text) || '<span class="hint">Nothing to preview yet.</span>'}</article>` : `<textarea rows="9" aria-label="Note text" data-k="noteText" placeholder="Write something…" maxlength="200000">${esc(note.text)}</textarea>`}
    <div class="row">${tool(ui.sub === 'preview' ? 'pencil' : 'eye', ui.sub === 'preview' ? 'Edit note' : 'Preview Markdown', 'preview')}
      <span class="hint grow">Autosaved locally</span>${tool('copy', 'Copy note', 'copyNote') + tool('file-down', 'Export note', 'saveNote')}
      ${active('teleprompter') ? tool('captions', 'Send to teleprompter', 'promptNote') : ''}</div></div>`;
}
function expandSnippet(text, clip = '') {
  const date = new Date();
  return text.replace(
    /\{\{(date|time|clipboard|year)\}\}/gi,
    (_, k) =>
      ({
        date: date.toLocaleDateString(),
        time: date.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }),
        clipboard: clip,
        year: date.getFullYear(),
      })[k.toLowerCase()]
  );
}
function snippets() {
  const draft = ui.temp.snippet;
  if (draft)
    return `<div class="card stack tight">
    <input data-k="trigger" aria-label="Trigger" placeholder="Name or trigger" value="${attr(draft.title)}" maxlength="100">
    <textarea rows="6" placeholder="Snippet text" data-k="snippetText" aria-label="Snippet text" maxlength="60000">${esc(draft.text)}</textarea>
    <div class="row wrap">${['date', 'time', 'year', 'clipboard'].map((k) => btn('{{' + k + '}}', 'placeholder', k, 's subtle')).join('')}</div>
    <div class="row">${btn('Cancel', 'cancelSnippet', '', 'grow')}${btn('Save snippet', 'saveSnippet', '', 'grow primary')}</div>
    </div>`;
  return `<div class="row">${search('query', 'Search snippets', ui.query)}${tool('plus', 'New snippet', 'editSnippet', '-1')}</div>
    ${
      S.lib.snippets.length
        ? `<div class="card flush list">${S.lib.snippets
            .map((s, i) =>
              (s.title + ' ' + s.text).toLowerCase().includes(ui.query.toLowerCase())
                ? `<div class="item">
      <button class="grow" style="display:block;text-align:left" ${action('insertSnippet', i, 'Copy expanded snippet')}><b class="ellipsis" style="display:block">${esc(s.title)}</b><span class="hint clamp">${esc(s.text.slice(0, 140))}</span></button>${tool('pencil', 'Edit', 'editSnippet', i, '', 14)}${tool('x', 'Delete', 'deleteSnippet', i, '', 14)}</div>`
                : ''
            )
            .join('')}</div>`
        : empty(
            'text-cursor-input',
            'Save a snippet',
            'Reuse text with date, time and clipboard variables.',
            btn('New snippet', 'editSnippet', '-1', 'primary', 'plus')
          )
    }
    <p class="hint">Choose a snippet to copy its expanded text. Search by name from the Command bar.</p>`;
}
function colorString(rgb, format) {
  if (format === 'rgb') return 'rgb(' + rgb.join(', ') + ')';
  if (format === 'hsl') {
    const [r, g, b] = rgb.map((x) => x / 255),
      max = Math.max(r, g, b),
      min = Math.min(r, g, b),
      l = (max + min) / 2,
      d = max - min;
    const h = !d
      ? 0
      : 60 * (max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4);
    const s = !d ? 0 : d / (1 - Math.abs(2 * l - 1));
    return `hsl(${Math.round(h)}, ${Math.round(s * 100)}%, ${Math.round(l * 100)}%)`;
  }
  return (
    '#' +
    rgb
      .map((n) => n.toString(16).padStart(2, '0'))
      .join('')
      .toUpperCase()
  );
}
function colorPicker() {
  return `<div class="card stack"><p>Point at a color on your screen, then hold <kbd>Space</kbd> or <kbd>Enter</kbd> briefly. Escape cancels.</p>${btn('Pick color', 'pick', '', 'primary', 'pipette')}</div>
    ${S.picker ? `<div class="card stack"><div style="height:68px;background:${colorString(S.picker)};border-radius:7px"></div>${['hex', 'rgb', 'hsl'].map((f) => btn(colorString(S.picker, f), 'copy', colorString(S.picker, f), 'wide', 'copy')).join('')}</div>` : ''}`;
}
const conversions = {
  csv: ['CSV', ['json', 'tsv']],
  tsv: ['TSV', ['csv', 'json']],
  json: ['JSON', ['csv', 'tsv']],
  md: ['Markdown', ['html', 'txt']],
  txt: ['Plain text', ['rtf', 'html']],
  html: ['HTML'],
  rtf: ['Rich text'],
};
function converterPage() {
  const src = ui.temp.convertFrom || 'csv',
    options = conversions[src][1],
    to = options.includes(ui.temp.convertTo) ? ui.temp.convertTo : options[0];
  const names = (list) => list.map((id) => [id, conversions[id][0]]);
  const symbols =
    src === 'json'
      ? 'Use an array of objects with matching keys. Nested values are unsupported.'
      : ['csv', 'tsv'].includes(src)
        ? 'Use a header row with unique names. Table values are kept as text.'
        : src === 'md'
          ? 'Link and image labels are preserved as text. Raw HTML is escaped.'
          : 'Text and line breaks are preserved.';
  const state = S.conversion || {};
  const status = state.error
    ? `<p class="hint" role="alert">${esc(state.error)}</p>`
    : state.size != null
      ? `<div class="row" role="status">${icon('circle-check', 17, 'good')}<b class="grow">${esc(state.format.toUpperCase())} saved</b><span class="hint">${bytes(state.size)}</span></div>`
      : '';
  return `<div class="card stack">
    <div class="row">${icon('file-text', 20, 'blue')}<strong class="grow">Convert a file</strong><span class="tag">Offline</span></div>
    <div class="list">${prefRow('From', '', select('convertFrom', 'Source format', src, names(Object.keys(conversions).filter((k) => conversions[k][1]))))}
    ${prefRow('To', '', select('convertTo', 'Output format', to, names(options)))}</div>
    <p class="hint">${esc(symbols)}</p>
    ${btn(state.busy ? 'Converting…' : 'Choose .' + src + ' file…', 'convertFile', src + ':' + to, 'primary', 'folder-open', state.busy)}
    <p class="tiny">UTF-8 files up to 4 MB. Choose a destination for a new copy.</p>${status}
 </div>
 ${active('mediaTools') ? item('images', 'Image tools', 'PNG, JPEG and WebP', 'tool', 'mediaTools') : ''}
 ${active('videoTools') ? item('film', 'Video converter', 'MP4, WebM and GIF', 'tool', 'videoTools') : ''}`;
}
function imageTools() {
  const im = ui.temp.image;
  return `<div class="card stack">
    <input data-persist type="file" hidden id="fileImage" accept="image/png,image/jpeg,image/webp,image/bmp">
    ${im ? `<img class="preview-image" src="${attr(im.url)}" alt="Image preview"><b class="ellipsis">${esc(im.name)}</b><p class="hint">${im.width} × ${im.height} pixels · ${bytes(im.size)}</p>` : '<p class="hint">Resize a PNG, JPEG, BMP or WebP on your PC. Your original stays unchanged.</p>'}
    ${btn(im ? 'Choose another image…' : 'Choose an image…', 'imagePick', '', '', 'images')}
    ${
      im
        ? `<div class="list">${prefRow(
            'Output',
            '',
            select('imageFormat', 'Output', im.format, [
              ['png', 'PNG'],
              ['jpeg', 'JPEG'],
              ['webp', 'WebP'],
            ])
          )}
      ${prefRow('Width', 'Height follows the original proportions.', `<input class="pref-input" aria-label="Image width" type="number" min="1" max="8192" data-k="imageWidth" value="${im.target}">`)}</div>
      ${btn('Export image…', 'exportImage', '', 'primary', 'download')}${active('screenOCR') ? btn('Recognize text', 'ocr', 'image', '', 'scan-text') : ''}`
        : ''
    }
  </div>`;
}
async function loadImage(file) {
  if (!file) return;
  if (!['image/png', 'image/jpeg', 'image/webp', 'image/bmp'].includes(file.type) || file.size > 32000000)
    throw Error('Choose a supported image under 32 MB.');
  const url = URL.createObjectURL(file),
    pic = new Image();
  pic.src = url;
  try {
    await pic.decode();
    if (pic.naturalWidth * pic.naturalHeight > 50000000) throw Error('Choose an image under 50 megapixels.');
  } catch (e) {
    URL.revokeObjectURL(url);
    throw e;
  }
  if (ui.temp.image) URL.revokeObjectURL(ui.temp.image.url);
  ui.temp.image = {
    url,
    pic,
    name: file.name,
    size: file.size,
    width: pic.naturalWidth,
    height: pic.naturalHeight,
    target: Math.min(pic.naturalWidth, 8192),
    format: 'png',
  };
  render();
}
function exportImage() {
  const im = ui.temp.image;
  if (!im) return;
  const c = document.createElement('canvas');
  c.width = clamp(im.target, 1, 8192);
  c.height = Math.max(1, Math.round((c.width * im.height) / im.width));
  if (c.height > 8192 || c.width * c.height > 26000000) return notice('Reduce the output size.', true);
  const ctx = c.getContext('2d');
  if (im.format === 'jpeg') {
    ctx.fillStyle = 'white';
    ctx.fillRect(0, 0, c.width, c.height);
  }
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(im.pic, 0, 0, c.width, c.height);
  const b = c.toDataURL('image/' + im.format, 0.92).split(',')[1];
  if (!b || b.length > 15000000) return notice('The output is too large. Reduce the width or use JPEG.', true);
  send('saveImage', { id: im.format, text: b });
}

function speechCard() {
  const p = S.speech || {},
    progress = (100 * (p.received || 0)) / (p.bytes || 1);
  const detail = p.installed
    ? 'Installed · Runs on this PC.'
    : p.downloading
      ? progress >= 100
        ? 'Verifying and installing…'
        : bytes(p.received) + ' of ' + bytes(p.bytes)
      : 'English · ' + (p.bytes ? bytes(p.bytes) : '53 MB') + ' download';
  return `<div class="card stack"><div class="row">${icon(p.installed ? 'package-check' : 'package', 20, 'blue')}<div class="grow"><b>Word tracking</b><p class="hint">${detail}</p></div>
    ${btn(p.downloading ? 'Cancel' : p.installed ? 'Remove' : 'Download', 'speech', p.downloading ? 'cancel' : p.installed ? 'remove' : 'download', 's ' + (p.downloading || p.installed ? '' : 'primary'), '', !active('teleprompter') && !p.installed && !p.downloading)}</div>
    ${p.downloading ? meter(progress) : ''}${p.error ? `<p class="hint danger">${esc(p.error)}</p>` : ''}
    <p class="hint">Follows the words you say with Vosk. The microphone runs only during voice or word playback. Audio stays on this PC.</p></div>`;
}
function scriptCount() {
  return (S.lib.script.replace(/\[[^\]\n]{1,300}\]/g, '').match(/\S+/g) || []).length;
}
function scriptInfo() {
  const wc = scriptCount();
  return fmt(wc) + ' words · ' + clockTime(Math.ceil((wc / P.readerWpm) * 60), false);
}
function teleprompter() {
  const mode = ui.temp.mode || 'manual';
  return `<div class="card stack tight">
    <div class="row"><strong class="grow">Script</strong>${tool('file-up', 'Open script…', 'importScript') + tool('file-down', 'Save script…', 'exportScript') + tool('trash-2', 'Clear script', 'clearScript')}</div>
    <textarea aria-label="Teleprompter script" data-k="script" rows="8" maxlength="240000" placeholder="Paste or type your script. Put stage cues in [brackets].">${esc(S.lib.script)}</textarea>
    <div class="row between hint"><span data-script-info>${scriptInfo()}</span><span>Autosaved</span></div>
  </div>
  <div class="card stack">
    ${segment('mode', mode, [
      ['manual', 'Timed'],
      ['voice', 'Voice'],
      ['words', 'Words'],
    ])}
    <p class="hint">${mode === 'words' ? 'Match spoken English to your script. Click any word to resume there.' : mode === 'voice' ? 'Advance at your reading speed while you speak. Pause when the room goes quiet.' : 'Set a reading speed or step through with the arrow keys.'}</p>
    <div class="list">${mode === 'words' ? '' : prefRange('Speed', 'readerWpm', 30, 450, 5, ' wpm')}${prefRange('Text', 'readerSize', 18, 96, 2, ' px')}${prefToggle('Mirror text', 'mirror')}</div>
    ${btn('Open reader', 'reader', mode, 'primary', 'captions', !scriptCount() || (mode === 'words' && !S.speech?.installed))}
  </div>${mode === 'words' ? speechCard() : ''}`;
}
const R = {
  index: 0,
  words: [],
  mode: 'manual',
  value: '',
  run: false,
  spoken: '',
  last: 0,
  speaking: 0,
  progress: 0,
  begin: 0,
  end: 0,
  view: -1,
  allowed: false,
};
const normalizeSpoken = (x) =>
  x
    .normalize('NFKD')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]/gu, '');
function loadReader(mode = 'manual') {
  stopReader();
  R.mode = mode;
  R.allowed = false;
  R.index = 0;
  R.value = S.lib.script;
  R.words = [];
  let last = 0,
    extra = '';
  for (const m of R.value.matchAll(/\[[^\]\n]{1,300}\]|\S+/g)) {
    const s = m[0],
      space = R.value.slice(last, m.index);
    last = m.index + s.length;
    if (s.startsWith('[') && s.endsWith(']')) {
      extra += space + s;
      continue;
    }
    R.words.push({ text: s, match: normalizeSpoken(s), space, extra });
    extra = '';
  }
  R.endCue = extra;
  R.view = -1;
  R.progress = 0;
  prevRoute = '';
}
function readerStatus() {
  if (R.index >= R.words.length) return R.words.length ? 'End of script' : 'No script';
  if (!R.run) return 'Paused';
  if (R.mode === 'manual') return 'Reading';
  return performance.now() < R.speaking ? 'Listening' : 'Mic on';
}
function readerView() {
  if (S.lib.script !== R.value) loadReader(R.mode);
  return `<section class="reader"><div class="reader-header row" data-drag>
    ${icon('captions', 18, 'blue')}<strong>Exavier</strong><span class="hint">${{ manual: 'Timed', voice: 'Voice', words: 'Words' }[R.mode]}</span>
    <span class="grow"></span><span class="hint" data-status>${readerStatus()}</span>
    ${tool('flip-horizontal', 'Mirror text', 'toggle', 'mirror', P.mirror ? 'is-on' : '') + tool(P.alwaysOnTop ? 'pin-off' : 'pin', 'Keep on top', 'toggle', 'alwaysOnTop', P.alwaysOnTop ? 'is-on' : '') + tool('pencil', 'Edit script', 'editReader') + tool('x', 'Close reader', 'hide')}</div>
    <div class="reader-body"><div class="reader-text ${P.mirror ? 'mirror' : ''}" style="font-size:${P.readerSize}px" aria-label="Script"><div class="reading" data-persist></div></div></div>
    <div class="reader-footer stack tight"><div class="row">${range('Script position', 'readPos', R.index, 0, Math.max(R.words.length, 1))}<span data-count class="hint num">${Math.min(R.index + 1, R.words.length)} / ${R.words.length}</span></div>
    <div class="row between wrap"><div class="row tight">
    ${tool('rotate-ccw', 'Restart · Home', 'readSeek', '0') + tool('skip-back', 'Previous word · ←', 'readStep', '-1') + tool(R.run ? 'pause' : 'play', R.run ? 'Pause · Space' : 'Read · Space', 'readPlay', '', 'read-play', 19, !R.words.length) + tool('skip-forward', 'Next word · →', 'readStep', '1')}</div>
    ${R.mode === 'words' ? '' : `<div class="row tight">${tool('minus', 'Slower', 'adjustReader', 'readerWpm:-5')}<span class="num">${P.readerWpm} wpm</span>${tool('plus', 'Faster', 'adjustReader', 'readerWpm:5')}</div>`}
    <div class="row tight">${tool('minus', 'Smaller text', 'adjustReader', 'readerSize:-2')}<span class="num">${P.readerSize} px</span>${tool('plus', 'Larger text', 'adjustReader', 'readerSize:2')}</div></div></div></section>`;
}
function drawReader(force = false) {
  if (S.kind !== 'reader') return;
  const target = app.querySelector('.reading');
  if (!target) return;
  if (!R.words.length) {
    target.innerHTML = '<span class="muted">Open the script editor to start reading.</span>';
    return;
  }
  const i = Math.min(R.index, R.words.length - 1);
  if (
    !target.firstElementChild ||
    R.view < 0 ||
    (i < R.begin + 18 && R.begin > 0) ||
    (i >= R.end - 26 && R.end < R.words.length)
  ) {
    R.begin = Math.max(0, i - 70);
    R.end = Math.min(R.words.length, i + 140);
    R.view = -1;
    target.innerHTML =
      R.words
        .slice(R.begin, R.end)
        .map(
          ({ text, extra, space }, idx) =>
            (extra ? `<em>${esc(extra)}</em>` : '') +
            esc(space) +
            `<span ${action('readSeek', R.begin + idx)}>${esc(text)}</span>`
        )
        .join('') + (R.end === R.words.length && R.endCue ? `<em>${esc(R.endCue)}</em>` : '');
    force = true;
  }
  const el = target.querySelector('[data-v="' + i + '"]');
  if (!el) return;
  if (R.view !== R.index || force) {
    for (const w of target.querySelectorAll('span')) {
      const ix = Number(w.dataset.v);
      w.className = ix < R.index ? 'read' : ix === R.index ? 'now' : '';
    }
    const shift = Math.max(0, el.offsetTop - target.parentElement.clientHeight * 0.31);
    target.style.transition = force ? 'none' : 'transform 155ms ease-out';
    target.style.transform = 'translateY(-' + Math.round(shift) + 'px)';
    R.view = R.index;
  }
  const slider = app.querySelector('[data-k=readPos]');
  if (slider && held !== slider) {
    slider.value = R.index;
    slider.style.setProperty('--fill', (100 * R.index) / R.words.length + '%');
  }
  app.querySelector('[data-status]').textContent = readerStatus();
  app.querySelector('[data-count]').textContent =
    Math.min(R.index + 1, R.words.length) + ' / ' + R.words.length;
}
function readSeek(n) {
  R.index = clamp(Math.round(n), 0, R.words.length);
  R.progress = 0;
  R.spoken = '';
  R.last = performance.now();
  if (R.index >= R.words.length && R.run) {
    stopReader();
    render();
  }
  drawReader();
}
function readTick() {
  if (!R.run) return;
  const t = performance.now(),
    d = clamp(t - R.last, 0, 300);
  R.last = t;
  if (R.mode === 'manual' || (R.mode === 'voice' && t < R.speaking)) {
    R.progress += (d * P.readerWpm) / 60000;
    if (R.progress >= 1) {
      const fraction = R.progress % 1;
      readSeek(R.index + Math.floor(R.progress));
      R.progress = fraction;
    }
  }
  const status = app.querySelector('[data-status]');
  if (status && status.textContent !== readerStatus()) status.textContent = readerStatus();
}
function stopReader() {
  clearInterval(R.loop);
  if (R.run && R.mode !== 'manual') send('voice', { action: 'stop' });
  R.run = false;
  R.spoken = '';
  R.speaking = 0;
}
function readPlay() {
  if (!R.words.length) return;
  if (R.run) {
    stopReader();
    render();
    return;
  }
  if (R.index >= R.words.length) readSeek(0);
  if (R.mode !== 'manual' && !R.allowed) {
    ask(
      'Use your microphone?',
      'Exavier listens while this script is playing. Pause or close the reader to stop. Audio is processed locally and never saved.',
      'Allow for this script',
      () => {
        R.allowed = true;
        readPlay();
      }
    );
    return;
  }
  R.run = true;
  R.last = performance.now();
  R.loop = setInterval(readTick, 45);
  if (R.mode !== 'manual') send('voice', { action: R.mode });
  render();
}
function onVoice(data) {
  if (!R.run || S.kind !== 'reader') return;
  if (data.error) {
    stopReader();
    R.allowed = false;
    notice(data.error, true);
    render();
    return;
  }
  if (data.speaking) R.speaking = performance.now() + 180;
  if (R.mode !== 'words') return;
  const heard = data.words.trim();
  if (heard && heard !== R.spoken) {
    const suffix = heard.split(/\s+/).map(normalizeSpoken).filter(Boolean).slice(-6);
    let best = 0,
      score = 0;
    for (let j = R.index; j < Math.min(R.words.length, R.index + 24); j++) {
      let n = 0;
      while (n < suffix.length && j >= n && R.words[j - n].match === suffix.at(-1 - n)) n++;
      if (n === 0 || (n === 1 && j > R.index + 3)) continue;
      const weight = n * 4 - (j - R.index) * 0.4;
      if (weight > score) {
        best = j + 1;
        score = weight;
      }
    }
    if (best > R.index) readSeek(best);
  }
  R.spoken = data.final ? '' : heard;
}

function textRecognition() {
  const { ocr: res, ocrLanguage: language, ocrBusy: busy, languages = [] } = ui.temp;
  return `<div class="card stack">
    <div class="row">${icon('scan-text', 19, 'blue')}<b class="grow">Windows OCR</b>${tool('settings-2', 'Windows language settings', 'launch', 'languages')}</div>
    ${select('ocrLanguage', 'Recognition language', language || '', [['', 'Windows default'], ...languages])}
    ${btn('Select screen area', 'ocr', 'snip', 'primary', 'scan', busy) + btn('Read clipboard image', 'ocr', 'clipboard', '', 'clipboard', busy)}
    ${busy ? btn('Cancel', 'ocr', 'cancel', 'subtle') : ''}
    <p class="hint">${busy ? 'Waiting for your selection or recognition result…' : 'The next image copied during selection is read locally. Windows may also save the snip. Select Copy below to replace the clipboard with text.'}</p>
  </div>${
    res && !busy
      ? res.text != null
        ? `<div class="card stack"><div class="row"><b class="grow">Recognized text</b>${tool('x', 'Clear result', 'clearOCR')}</div>
    <textarea rows="7" data-k="ocrText" aria-label="Recognized text" placeholder="No text detected. Try a larger crop.">${esc(res.text)}</textarea>
    <span class="hint">${esc(res.language)}</span><div class="row">${btn('Copy', 'copyOCR', '', 'grow primary', 'copy')}${active('scratchpad') ? btn('New note', 'ocrNote', '', 'grow', 'notebook-pen') : ''}</div></div>`
        : `<div class="card stack"><p>${esc(res.error)}</p>${btn('Language settings', 'launch', 'languages', '', 'external-link')}</div>`
      : ''
  }`;
}
function recognizeText(action) {
  let text = '';
  if (action === 'image') {
    const im = ui.temp.image;
    if (!im) return;
    const canvas = document.createElement('canvas'),
      scale = Math.min(1, 3600 / Math.max(im.width, im.height));
    canvas.width = Math.max(1, Math.round(im.width * scale));
    canvas.height = Math.max(1, Math.round(im.height * scale));
    const ctx = canvas.getContext('2d');
    ctx.fillStyle = 'white';
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(im.pic, 0, 0, canvas.width, canvas.height);
    text = canvas.toDataURL('image/png').split(',')[1] || '';
    if (!text || text.length >= 15000000) return notice('Select a smaller or less detailed region.', true);
  }
  ui.temp.ocrBusy = action !== 'cancel';
  delete ui.temp.ocr;
  if (action === 'image') showTool('screenOCR');
  else render();
  send('ocr', { action, lang: ui.temp.ocrLanguage || '', text });
}

function videoOptions() {
  return (ui.temp.video ??= { format: 'mp4', width: 1280, quality: 24, start: 0, seconds: 0, mute: false });
}
function encoderAction(action) {
  if (action === 'cancel') {
    send('encoder', { action });
    return;
  }
  if (action === 'remove') {
    ask(
      'Remove the video converter?',
      'Delete the downloaded encoder and remove the feature from Exavier. Your original files and exports stay where they are.',
      'Remove',
      () => send('encoder', { action }),
      true
    );
    return;
  }
  ask(
    'Download video converter?',
    'Install a verified ' +
      (S.encoder.bytes ? bytes(S.encoder.bytes) : '37 MB') +
      ' download from PyPI. FFmpeg 9.0.2 will use about 101 MB on this PC. Conversion is local.',
    'Download',
    () => send('encoder', { action: 'download' })
  );
}
function encoderCard() {
  const p = S.encoder || {},
    progress = (100 * (p.received || 0)) / (p.bytes || 1);
  const detail = p.installed
    ? 'Installed · ' + bytes(p.size)
    : p.downloading
      ? progress >= 100
        ? 'Verifying and installing…'
        : bytes(p.received) + ' of ' + bytes(p.bytes)
      : p.exists
        ? 'Damaged · Remove and download again'
        : (p.bytes ? bytes(p.bytes) : '37 MB') + ' download';
  const which = p.downloading ? 'cancel' : p.exists ? 'remove' : 'download';
  return `<div class="card stack"><div class="row">${icon(p.installed ? 'package-check' : 'film', 20, 'blue')}<div class="grow"><b>Video converter</b><p class="hint">${detail}</p></div>
      ${btn(cap(which), 'encoder', which, 's ' + (which === 'download' ? 'primary' : ''), '', S.video.busy && which === 'remove')}</div>
      ${p.downloading ? meter(progress) : ''}${p.error ? `<p class="hint danger">${esc(p.error)}</p>` : ''}
      <p class="hint">Compress videos, trim clips and make GIFs with FFmpeg 9.0.2 from the ImageIO distribution. Processing stays on this PC.</p>
      ${p.installed ? btn(active('videoTools') ? 'Open video converter' : installed('videoTools') ? 'Enable' : 'Add to panel', active('videoTools') ? 'tool' : installed('videoTools') ? 'enable' : 'install', 'videoTools', 'wide') : ''}</div>`;
}
function downloadsSettings() {
  return `<p class="hint">Only these extras need network access to install. The other features are included with Exavier and install offline.</p>
    ${section('Media', encoderCard())}
    ${section('Teleprompter', speechCard() + (!active('teleprompter') ? `<div class="row">${btn(installed('teleprompter') ? 'Enable teleprompter' : 'Install teleprompter', installed('teleprompter') ? 'enable' : 'install', 'teleprompter', 's')}</div>` : btn('Teleprompter settings', 'page', 'reader', 's', 'captions')))}
    ${section('Storage', list(prefRow('Local installation', 'Downloads live in the Exavier folder. Settings backups exclude these files.', btn('Open folder', 'launch', 'data', 's', 'folder-open'))))}`;
}
function videoTools() {
  if (!S.encoder.installed) return encoderCard();
  const cfg = videoOptions(),
    gif = cfg.format === 'gif',
    v = S.video || {};
  if (v.busy)
    return `<div class="card stack"><div class="row">${icon('film', 20, 'blue')}<h3>Exporting video…</h3></div>
    <p class="hint">${v.elapsed ? clockTime(v.elapsed) + ' processed · ' + bytes(v.size) : 'Verifying the encoder…'}</p>
    ${cfg.seconds > 0 ? meter((100 * (v.elapsed || 0)) / cfg.seconds) : ''}${btn('Stop export', 'convertVideo', 'cancel') + ''}</div>`;
  const seconds = (key, title, description) =>
    prefRow(
      title,
      description,
      `<input type="number" class="pref-input" style="width:76px" data-k="video:${key}" min="${key === 'seconds' && gif ? 1 : 0}" max="${key === 'seconds' && gif ? 60 : 86400}" aria-label="${title}" value="${cfg[key]}">`
    );
  return `<div class="card stack">
    <div class="row">${icon('film', 18, 'blue')}<strong class="grow">Export settings</strong>${tool('package', 'Download settings', 'settings', 'downloads')}</div>
    <div class="list">
      ${prefRow(
        'Format',
        '',
        select('video:format', 'Output format', cfg.format, [
          ['mp4', 'MP4 · H.264'],
          ['webm', 'WebM · VP9'],
          ['gif', 'GIF · 12 fps'],
        ])
      )}
      ${prefRow(
        'Max width',
        '',
        select(
          'video:width',
          'Output width',
          cfg.width,
          [320, 480, 640, 854, 1280, 1920, 2560, 3840].filter((n) => !gif || n < 900).map((n) => [n, n + ' px'])
        )
      )}
      ${
        gif
          ? ''
          : prefRow(
              'Quality',
              '',
              select('video:quality', 'Video quality', cfg.quality, [
                [18, 'High'],
                [24, 'Balanced'],
                [32, 'Smaller file'],
              ])
            )
      }
      ${seconds('start', 'Start at', 'Seconds from start') + seconds('seconds', 'Duration', gif ? '1 to 60 seconds' : 'Seconds · 0 to end')}
      ${gif ? '' : prefRow('Remove sound', '', toggle('videoMute', '', cfg.mute, 'Remove sound'))}
    </div>
    ${btn('Choose video and export…', 'convertVideo', 'start', 'primary', 'folder-open')}
    <p class="hint">Select a local MP4, MOV, M4V, MKV, AVI or WebM, then choose a new file name. The original is preserved.</p>
  </div>${v.error ? `<p class="hint">${esc(v.error)}</p>` : v.done ? `<div class="card stack tight"><b class="good">Export complete</b><div class="ellipsis">${esc(v.file)}</div><p class="hint">${bytes(v.size)}</p></div>` : ''}`;
}

function connectedDevices() {
  const info = S.peripherals;
  return `<div class="row">${btn('Windows devices', 'launch', 'bluetooth', 'grow', 'external-link')}${tool('refresh-cw', 'Refresh devices', 'peripherals')}</div>
    ${
      info?.length
        ? `<div class="card flush list">${info.map((d) => `<div class="item">${icon(d.icon, 17)}<div class="grow"><b class="clamp" title="${attr(d.name)}">${esc(d.name)}</b><p class="hint">${esc(d.kind)}</p></div>${d.count > 1 ? `<span class="tag">× ${d.count}</span>` : ''}</div>`).join('')}</div>`
        : empty('cable', info ? 'No devices reported' : 'Reading devices…')
    }
    <p class="tiny">Includes physical and virtual devices that Windows marks as present.</p>`;
}
function wirelessAccessories() {
  const d = S.accessories;
  const rows = (d?.items || [])
    .map(
      (
        item
      ) => `<div class="item">${icon('bluetooth', 18)}<div class="grow"><b class="ellipsis" style="display:block" title="${attr(item.name)}">${esc(item.name)}</b><div class="hint">Connected</div></div>
    ${known(item.battery) ? `<span class="row num ${item.battery < 20 ? 'danger' : 'good'}">${icon(item.battery < 60 ? 'battery-medium' : 'battery-full', 17)}${pct(item.battery)}</span>` : '<span class="tiny">No reading</span>'}</div>`
    )
    .join('');
  return `<div class="row">${btn('Bluetooth settings', 'launch', 'bluetooth', 'grow', 'bluetooth')}${tool('refresh-cw', 'Refresh Bluetooth devices', 'accessories')}</div>
    ${rows ? `<div class="card flush list">${rows}</div>` : empty('headphones', d ? (d.available ? 'No connected accessories' : 'Bluetooth unavailable') : 'Looking for accessories…', 'Windows reports battery levels only for supported devices.')}`;
}

function installedApps() {
  const q = ui.query.toLowerCase().trim(),
    limit = ui.temp.appLimit || 30;
  const list = (S.programs || []).filter((d) =>
    [d.name, d.publisher, d.version].join(' ').toLowerCase().includes(q)
  );
  const bySize = ui.temp.appSort === 'size';
  if (bySize) list.sort((a, b) => b.size - a.size);
  return `<div class="row">${search('query', 'Search installed apps', ui.query)}${tool('refresh-cw', 'Refresh installed apps', 'programs')}</div>
  <div class="row"><strong class="grow muted">${S.programs ? fmt(list.length) + ' desktop apps' : 'Checking apps…'}</strong>
    ${btn('Name', 'appSort', 'name', bySize ? 's' : 's soft') + btn('Size', 'appSort', 'size', bySize ? 's soft' : 's')}</div>
  ${btn('Manage in Windows', 'launch', 'apps', 'primary', 'external-link')}
  <p class="tiny">Windows handles removal. Sizes are publisher estimates. To find a Store app, open the full Windows list.</p>
  ${
    list.length
      ? `<div class="card list flush">${list
          .slice(0, limit)
          .map(
            (d) => `<div class="item">
    <div class="grow"><strong class="clamp" title="${attr(d.name)}">${esc(d.name)}</strong>
    <p class="hint ellipsis" title="${attr(d.publisher)}">${esc([d.publisher, d.version].filter(Boolean).join(' · '))}</p>
    ${d.size ? `<span class="tiny num">${bytes(d.size)}</span>` : ''}</div>
    ${tool('copy', 'Copy app name', 'copyResult', d.name)}</div>`
          )
          .join('')}</div>`
      : S.programs
        ? empty('search', 'No desktop apps found', 'Try another search or see the full list in Windows.')
        : ''
  }
  ${list.length > limit ? btn('Show more', 'morePrograms') : ''}`;
}
