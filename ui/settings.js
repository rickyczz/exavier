// SPDX-License-Identifier: GPL-3.0-or-later
const pages = [
  [
    'Essentials',
    [
      ['general', 'settings', 'General', 'panel tray shortcuts launch theme appearance accent'],
      ['features', 'layout-grid', 'Features', 'install uninstall bundles add remove'],
      [
        'downloads',
        'download',
        'Downloads',
        'packages extensions media video ffmpeg english vosk word tracking',
      ],
      ['layout', 'panels-top-left', 'Panel layout', 'customize hide reorder compact size'],
      ['energy', 'zap', 'Energy', 'keep awake timer battery brightness'],
      ['monitor', 'activity', 'Monitor', 'system cpu gpu memory network power storage alerts'],
      ['sound', 'sliders-horizontal', 'Sound', 'microphone mixer audio spotify music'],
    ],
  ],
  [
    'Desktop',
    [
      ['island', 'panel-top', 'Dynamic Island', 'notch tools music display'],
      ['calendar', 'calendar-days', 'Calendar', 'google calendar icloud apple events subscription ical ics'],
      [
        'agents',
        'bot',
        'AI usage',
        'codex claude opencode cursor copilot tokens limits cost price pricing sessions api',
      ],
      ['windows', 'panels-left-bottom', 'Window controls', 'snap switcher close mouse scroll'],
      ['keys', 'keyboard', 'Shortcuts', 'hotkeys keyboard microphone open'],
    ],
  ],
  [
    'Tools',
    [
      ['files', 'clipboard-list', 'Clipboard & files', 'clipboard paste plain text snippets shelf tracking'],
      ['utilities', 'wrench', 'Utilities', 'apps quick toggles tools screenshot notes command'],
      ['reader', 'captions', 'Teleprompter', 'script reading speed mirror voice offline'],
    ],
  ],
  [
    'Exavier',
    [
      ['permissions', 'shield-check', 'Permissions', 'privacy access data'],
      ['backup', 'archive', 'Backup & restore', 'export import reset preferences'],
      ['about', 'info', 'About', 'version license'],
    ],
  ],
];
const pageList = pages.flatMap((p) => p[1]);
const bundles = [
  [
    'Essentials',
    'star',
    'Keep awake, Sound, System and Network with the compact island.',
    [
      'mixer',
      'soundOutputSwitcher',
      'micMute',
      'keepAwake',
      'monitorCPU',
      'monitorGPU',
      'monitorMemory',
      'monitorNetwork',
      'music',
      'notch',
    ],
  ],
  [
    'Windows',
    'panels-top-left',
    'Switch, move and arrange windows with quick access to tools.',
    ['switcher', 'windowLayout', 'quitApps', 'quickLauncher', 'quickToggles', 'commandBar'],
  ],
  [
    'Battery and quiet',
    'battery',
    'Just battery, memory, processor and a focus timer.',
    ['monitorPower', 'monitorMemory', 'monitorCPU', 'notchTimer'],
  ],
];
function sidebar() {
  const q = ui.settingsQuery.toLowerCase().trim();
  const links = pages
    .map(([title, items]) => {
      const shown = items.filter(([id, i, name, k]) => !q || (name + ' ' + k).toLowerCase().includes(q));
      if (!shown.length) return '';
      return `<section><div class="cat-title">${esc(title)}</div>${shown.map(([id, i, name]) => `<button class="category ${ui.page === id ? 'selected' : ''}" ${action('page', id)}>${icon(i, 16)}<span>${esc(name)}</span></button>`).join('')}</section>`;
    })
    .join('');
  return `<aside class="sidebar">
    ${search('settingsQuery', 'Search settings', ui.settingsQuery)}
    ${select(
      'page',
      'Settings page',
      ui.page,
      pageList.map(([id, i, title]) => [id, title])
    )}
    <nav class="categories" aria-label="Settings">
      ${links || '<p class="hint">Search results appear on the right.</p>'}
    </nav>
    <div class="about-row"><span class="wordmark">${MARK}</span><strong class="grow">Exavier</strong>${tool('panel-top-open', 'Open tray panel', 'showPanel')}</div>
  </aside>`;
}
function section(title, content, caption = '') {
  return `<section class="section">${title ? `<h2>${esc(title)}</h2>` : ''}${content}${caption ? `<p class="hint">${esc(caption)}</p>` : ''}</section>`;
}
const list = (rows) => `<div class="card list">${rows}</div>`;
function prefRow(title, desc, control, cls = '', logo = '') {
  return `<div class="pair ${cls}">${logo}<div class="grow"><strong>${esc(title)}</strong>${desc ? `<p class="hint">${esc(desc)}</p>` : ''}</div><div class="control-value">${control}</div></div>`;
}
const prefToggle = (title, key, desc = '') => prefRow(title, desc, toggle('toggle', key, P[key], title));
const prefRange = (title, key, min, max, step, unit = '', desc = '') =>
  prefRow(
    title,
    desc,
    range(title, 'pref:' + key, P[key], min, max, step) +
      `<output data-unit="${unit}">${P[key]}${unit}</output>`,
    'range-pair'
  );
const prefSelect = (title, key, items, desc = '') =>
  prefRow(title, desc, select('pref:' + key, title, P[key], items));
function featureRow(f, hub) {
  const has = installed(f.id),
    on = active(f.id),
    video = f.id === 'videoTools';
  const label =
    video && S.encoder.downloading
      ? 'Cancel'
      : has
        ? 'Uninstall'
        : video && !S.encoder.installed
          ? 'Download'
          : 'Install';
  return `<div class="feature" data-key="${f.id}">
    <span class="feature-icon">${icon(f.icon, 18)}</span>
    <button class="feature-text" ${action('featureInfo', f.id)}><span class="title"><strong>${esc(f.title)}</strong>
      ${hub ? `<span class="tag">${has && !on ? 'Off' : requiredTools(f.id) ? 'Setup needed' : esc(f.energy)}</span>` : ''}</span>
      <span class="hint">${esc(f.desc)}</span></button>
    ${hub ? btn(label, 'install', f.id, 's ' + (has ? '' : 'install')) : has ? toggle('enable', f.id, on, f.title) : btn(label, 'install', f.id, 's install')}
  </div>`;
}
function featureList(ids, hub = false) {
  const rows = ids.map((id) => features[id]).filter(Boolean);
  return rows.length
    ? `<div class="card features-list">${rows.map((f) => featureRow(f, hub)).join('')}</div>`
    : '';
}
function featureGroups(items, hub) {
  const groups = [...new Set(items.map((f) => f.group))];
  return groups
    .map((g) =>
      section(
        g,
        featureList(
          items.filter((f) => f.group === g).map((f) => f.id),
          hub
        )
      )
    )
    .join('');
}
function featuresHub() {
  const n = P.installed.length;
  const filtered = defs.filter(
    (f) => ui.featureFilter === 'all' || installed(f.id) === (ui.featureFilter === 'installed')
  );
  return `<div class="card hub-intro">
    ${segment(
      'hub',
      'features',
      [
        ['features', 'Features'],
        ['permissions', 'Permissions'],
      ],
      'accent'
    )}<hr>
    <p class="hint">Install only what you use. Uninstalled features disappear from the panel and stop running. Their settings stay here.</p>
    <hr><div class="row wrap"><span class="grow summary-count" style="flex-basis:110px">${n} of ${defs.length} installed</span>${btn('Downloads', 'page', 'downloads', 's', 'download')}${btn(
      'Install bundled',
      'bulk',
      'all',
      's',
      '',
      defs.every((f) => installed(f.id) || (f.id === 'videoTools' && !S.encoder.installed))
    )}${btn('Uninstall all', 'bulk', 'none', 's', '', !n)}</div>
  </div>
  ${section(
    'Start with a bundle',
    `<div class="bundles card">${bundles
      .map(
        ([name, i, desc, ids], j) => `<article class="bundle">
    <h3 class="row">${icon(i, 16, 'blue')}${esc(name)}</h3><p>${esc(desc)}</p>${btn('Apply', 'bundle', j, 's')}</article>`
      )
      .join('')}</div>`,
    'Choose a starting set, then add or remove individual features.'
  )}
  <div class="row between wrap"><h2>All features</h2>${segment(
    'featureFilter',
    ui.featureFilter,
    [
      ['all', 'All'],
      ['installed', 'Installed'],
      ['more', 'Available'],
    ],
    'narrow'
  )}</div>
  ${featureGroups(filtered, true) || empty('check', 'No features in this filter', 'Try another filter.')}`;
}
function permissions() {
  const rows = [
    ['AI session data', 'notchAgents', 'Usage counters, project names and limits stay in memory.'],
    ['Clipboard history', 'clipboardHistory', 'New text copies stay in memory only. Disable to clear.'],
    ['Clipboard expiry', 'autoClear', 'Clear clipboard content after the configured delay.'],
    ['Pointer location', 'focusMouse', 'Used to activate the window you point at.'],
    [
      'Audio defaults',
      'audioPriority',
      'Switches ranked outputs and inputs when a preferred device connects or disconnects.',
    ],
    ['Background alerts', 'alerts', 'Checks enabled system readings while the panel is hidden.'],
  ];
  return `<div class="card hub-intro">${segment(
    'hub',
    'permissions',
    [
      ['features', 'Features'],
      ['permissions', 'Permissions'],
    ],
    'accent'
  )}<hr>
    <p class="hint">Access follows your choices. Sensitive features always need a separate switch after installation.</p></div>
    ${section('Optional access', list(rows.map(([title, id, desc]) => prefRow(title, desc, installed(id) ? toggle('enable', id, active(id), title) : btn('Install', 'install', id, 's'))).join('')))}
    ${section(
      'Windows permissions',
      list(
        prefRow(
          'Media sessions',
          'Read track details and send supported commands through Windows.',
          installed('music')
            ? toggle('enable', 'music', active('music'), 'Media sessions')
            : btn('Install', 'install', 'music', 's')
        ) +
          prefRow(
            'Microphone',
            'Device controls use Windows Core Audio. Voice reading asks before listening.',
            btn('Privacy', 'launch', 'micPrivacy', 's', 'external-link')
          ) +
          prefRow(
            'Notifications',
            'Timer completions and optional system alerts.',
            btn('Settings', 'launch', 'notifications', 's', 'external-link')
          )
      )
    )}
    ${section('Local data', list(prefRow('Exavier folder', 'Your settings, notes, scripts and snippets live on this PC. Backups exclude the notebook.', btn('Open', 'launch', 'data', 's', 'folder-open'))))}`;
}
const paints = [
  ['Black', '#000000'],
  ['White', '#ffffff'],
  ['Blue', '#1546a0'],
  ['Red', '#b32235'],
];
function colorSetting(key, title) {
  const picked = P[key] || '';
  const current =
    picked || (key === 'islandColor' ? '#000000' : root.classList.contains('light') ? '#f3f3f5' : '#191919');
  const circles = paints
    .map(
      ([name, color]) =>
        `<button aria-pressed="${picked === color}" ${action('paint', key + ':' + color, title + ' · ' + name)} style="background:${color};color:${solidInk(color)}">${picked === color ? icon('check', 14) : ''}</button>`
    )
    .join('');
  return prefRow(
    title,
    picked ? picked.toUpperCase() : 'Default',
    `<div class="solid-palette">
 ${circles}<label class="custom-paint" title="Choose any color" style="--paint:${current}"><input type="color" aria-label="Custom ${attr(title.toLowerCase())}" data-k="pref:${key}" value="${current}"></label>
 <button class="reset-paint" ${action('paint', key + ':', 'Reset ' + title.toLowerCase())}>${icon('rotate-ccw', 14)}</button>
 </div>`,
    'solid-field'
  );
}
function general() {
  const colors = [
    '#0a84ff',
    '#5e68ee',
    '#ae5cfa',
    '#ef4e89',
    '#e84945',
    '#ff9f0a',
    '#23bc69',
    '#20c6bd',
    '#83848c',
  ];
  return `${section(
    'Appearance',
    list(
      prefRow(
        'Theme',
        '',
        segment(
          'theme',
          P.panelColor ? 'solid' : P.theme,
          [
            ['system', 'System'],
            ['light', 'Light'],
            ['dark', 'Dark'],
            ['solid', 'Solid'],
          ],
          'narrow'
        )
      ) +
        colorSetting('panelColor', 'App color') +
        colorSetting('islandColor', 'Island color') +
        prefRow(
          'Accent color',
          '',
          `<div class="swatches">${colors.map((c) => `<button aria-pressed="${P.accent === c}" ${action('accent', c, 'Use ' + c)} style="background:${c};--chosen:${c}"></button>`).join('')}<label class="custom-paint" title="Custom accent" style="--paint:${P.accent}"><input type="color" data-k="pref:accent" aria-label="Custom accent" value="${P.accent}"></label></div>`
        ) +
        prefToggle('Compact layout', 'compact', 'Use tighter rows and shorter descriptions.') +
        prefRange('Text size', 'textScale', 90, 130, 5, '%') +
        prefToggle('Reduce motion', 'reducedMotion')
    )
  )}
    ${section(
      'Tray panel',
      list(
        prefRange('Panel width', 'width', 316, 520, 4, ' px') +
          prefToggle('Show Exavier mark', 'showMark') +
          prefToggle('Keep panel open', 'pinned', 'Stay above other apps until you dismiss it.') +
          prefToggle('Remember position', 'rememberPosition', 'Drag the panel by its header to move it.') +
          prefRow(
            'Reset position',
            'Return to the notification area.',
            btn('Reset', 'resetPosition', '', 's')
          ) +
          prefSelect(
            'Tray icon',
            'trayIcon',
            [
              ['mark', 'Exavier mark'],
              ['cpu', 'CPU %'],
              ['memory', 'Memory %'],
              ['battery', 'Battery %'],
            ],
            'Show a live percentage in your accent color. The mark returns if the reading is unavailable.'
          ) +
          prefSelect('Tray tooltip', 'readout', [
            ['summary', 'Summary'],
            ['cpu', 'CPU usage'],
            ['memory', 'Memory'],
            ['network', 'Network'],
            ['none', 'App name only'],
          ]) +
          prefToggle('Start in the tray', 'startHidden', 'Hide the main panel when Exavier starts.') +
          prefRow(
            'Panel layout',
            'Reorder sections and choose which ones to show.',
            btn('Customize', 'page', 'layout', 's')
          )
      )
    )}
      ${section('Startup', list(prefRow('Launch at sign-in', 'Start Exavier when you sign in to Windows.', toggle('startup', '', S.startup, 'Launch at sign-in'))))}`;
}
function orderRows(key, ids) {
  return ids
    .map((id, i) => {
      const panel = key === 'order',
        sound = key === 'soundOrder',
        utilities = key === 'utilityOrder',
        f = features[id];
      const group = {
        player: ['Now playing', 'music'],
        devices: ['Output and microphone', 'headphones'],
        apps: ['Volume mixer', 'sliders-horizontal'],
      };
      const [name, ic] = panel ? sections[id] : sound ? group[id] : [f.title, f.icon];
      const shown = panel
        ? !P.hidden.includes(id)
        : sound
          ? !P.soundFolded.includes(id)
          : utilities
            ? !P.hideTools.includes(id)
            : active(id);
      return `<div class="layout-row ${shown ? '' : 'off'}" data-key="${id}" draggable="true" data-sort="${key}" data-index="${i}">
      ${icon('grip-vertical', 14, 'muted')}${icon(ic, 16, 'blue')}<span class="grow">${esc(name)}</span>
      ${tool('chevron-up', 'Move up', 'reorder', key + ':' + i + ':-1', '', 15, i === 0)}${tool('chevron-down', 'Move down', 'reorder', key + ':' + i + ':1', '', 15, i === ids.length - 1)}
      ${panel ? toggle('section', id, shown, 'Show ' + name, true) : sound ? toggle('foldSound', id, shown, 'Expand ' + name, true) : utilities ? toggle('showUtility', id, shown, 'Show ' + name, true) : tool('x', 'Remove', 'removeOrder', key + ':' + id, '', 14)}
    </div>`;
    })
    .join('');
}
const layoutStyles = {
  classic: { width: 332, compact: false, tabLabels: false, bottomTabs: false, textScale: 100, maxHeight: 0 },
  compact: { width: 316, compact: true, tabLabels: false, bottomTabs: false, textScale: 95, maxHeight: 560 },
  labeled: { width: 392, compact: false, tabLabels: true, bottomTabs: true, textScale: 110, maxHeight: 800 },
};
function savedLayouts() {
  const layouts = Object.keys(P.layouts || {});
  return `<div class="card stack">
    <div class="row layout-picks">${Object.entries(layoutStyles)
      .map(
        ([
          id,
          style,
        ]) => `<button class="layout-pick ${id} ${Object.entries(style).every(([k, v]) => P[k] === v) ? 'picked' : ''}" ${action('applyStyle', id, cap(id) + ' · ' + style.width + ' px')}>
      <span class="layout-swatch"><i></i><b></b><b></b></span>${cap(id)}</button>`
      )
      .join('')}</div>
    ${layouts.length ? list(layouts.map((name) => prefRow(name, '', btn('Apply', 'loadLayout', name, 's') + tool('trash-2', 'Delete layout', 'deleteLayout', name, '', 14))).join('')) : ''}
    <div class="row"><input class="grow" type="text" data-k="layoutName" value="${attr(ui.temp.layoutName || '')}" placeholder="Name this layout" maxlength="32" aria-label="Layout name">
    ${btn('Save', 'saveLayout', '', 's', 'save')}</div>
  </div>`;
}
function layoutPage() {
  const tabs = visibleTabs();
  return `<div class="pref-preview card">
    ${panelTabs(tabs, true) || '<span class="hint">All sections are hidden</span>'}
    <span class="hint">Select a tab to open it in the panel.</span>
  </div>
  ${section('Layouts', savedLayouts(), 'Save up to eight looks, including colors, tab order, favorites and island sections. Applying a layout leaves installed features and permissions unchanged.')}
  ${section(
    'Appearance',
    list(
      prefToggle('Show tab names', 'tabLabels', 'Display icons and names in a grid.') +
        prefToggle('Tabs at the bottom', 'bottomTabs') +
        prefSelect('Open to', 'startupTab', [['', 'Last view'], ...tabs.map((id) => [id, sections[id][0]])]) +
        prefSelect('Open near', 'anchor', [
          ['tray', 'Tray icon'],
          ['cursor', 'Pointer'],
          ['topLeft', 'Top left'],
          ['topRight', 'Top right'],
          ['bottomLeft', 'Bottom left'],
          ['bottomRight', 'Bottom right'],
          ['center', 'Screen center'],
        ]) +
        prefSelect(
          'Maximum height',
          'maxHeight',
          [
            [0, 'Automatic'],
            [440, '440 px'],
            [560, '560 px'],
            [680, '680 px'],
            [800, '800 px'],
            [960, '960 px'],
          ],
          'Taller pages scroll inside the panel.'
        ) +
        prefRange('Panel width', 'width', 316, 520, 4, ' px') +
        prefToggle('Compact layout', 'compact')
    )
  )}
  ${section('Panel sections', list(orderRows('order', P.order)), 'Drag or use the arrows to reorder. A section appears when at least one of its features is installed. Hiding it keeps the feature running.')}
  <div class="row between wrap">${btn('Restore default layout', 'resetLayout', '', '', 'rotate-ccw')}${btn('Show panel', 'showPanel', '', 'primary')}</div>`;
}
