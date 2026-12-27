// SPDX-License-Identifier: GPL-3.0-or-later
const settingsFor = {
  monitor: 'Monitor',
  sound: 'Sound',
  files: 'Clipboard & files',
  windows: 'Windows',
  utilities: 'Tools',
};
const islandOptions = [
  'music',
  'keepAwake',
  'mixer',
  'monitorCPU',
  'monitorNetwork',
  'notchAgents',
  'notchTimer',
  'notchCalendar',
  'notchDownloads',
  'scratchpad',
  'notchAccessories',
];
const providerNames = ['Codex', 'Claude', 'OpenCode', 'Copilot', 'Cursor'];
function sortableChoices(key, options) {
  const available = options.filter((id) => !P[key].includes(id) && installed(id));
  const add = available.length
    ? select('add:' + key, 'Add a feature', '', [
        ['', 'Add a feature…'],
        ...available.map((id) => [id, features[id].title]),
      ])
    : '';
  return list(
    orderRows(
      key,
      P[key].filter((id) => features[id] && (key !== 'islandSections' || installed(id)))
    ) + `<div class="pair">${add}${btn('Manage features', 'page', 'features', 's')}</div>`
  );
}
const dockPositions = [
  ['topLeft', 'Top left'],
  ['top', 'Top center'],
  ['topRight', 'Top right'],
  ['left', 'Left'],
  ['center', 'Center'],
  ['right', 'Right'],
  ['bottomLeft', 'Bottom left'],
  ['bottom', 'Bottom center'],
  ['bottomRight', 'Bottom right'],
];
function sizeExample(width) {
  const el = app.querySelector('.island-example');
  if (!el) return;
  el.style.width = (width * 100) / 640 + '%';
  el.querySelector('[data-width]').textContent = width + ' px';
}
function islandSettings() {
  const dock = dockPositions.find(([id]) => id === P.islandDock)?.[1] || 'Custom position';
  const choices = [
    ['clock', 'Clock'],
    ['system', 'CPU load'],
    ['network', 'Network speed'],
    ['volume', 'Output volume'],
    ['awake', 'Keep awake'],
    ['mark', 'Logo only'],
  ].filter(([k]) => !glanceSource[k] || active(glanceSource[k]));
  const preview = `<div class="card pref-preview island-demo">
   <div class="island-example" style="width:${(P.islandWidth * 100) / 640}%;background:${P.islandColor || '#000'};color:${solidInk(P.islandColor || '#000')}"><i class="wordmark">${MARK}</i><strong class="num" data-width>${P.islandWidth} px</strong>${icon('audio-lines', 16)}</div>
   ${prefRange('Expanded width', 'islandWidth', 332, 640, 4, ' px')}
   <span class="hint">${active('notch') ? 'Drag to preview the full size on your display.' : 'Enable Dynamic Island for a live preview.'}</span>
 </div>`;
  const docking = `<div class="pair placement"><div class="grow stack tight"><strong>${esc(dock)}</strong><p class="hint">Choose an anchor or drag the grip on the island.</p></div><div class="dock-map" role="group" aria-label="Island position">${dockPositions.map(([id, name]) => `<button ${action('dockIsland', id, name)} aria-pressed="${P.islandDock === id}"><i></i></button>`).join('')}</div></div>`;
  return (
    (installed('notch')
      ? preview +
        section(
          'Position',
          list(
            docking +
              prefSelect(
                'Display',
                'islandDisplay',
                (S.displays.length ? S.displays : [{ name: 'Primary display' }]).map((d, i) => [i, d.name])
              ) +
              (P.islandDock === 'free' || P.islandDock === 'center'
                ? ''
                : prefRange('Edge spacing', 'islandOffset', 0, 120, 2, ' px')) +
              prefToggle(
                'Lock position',
                'islandLocked',
                'Prevent accidental dragging. You can still move it from here.'
              )
          )
        ) +
        section(
          'When the panel closes',
          list(
            prefSelect(
              'Visibility',
              'islandMode',
              [
                ['minimized', 'Minimize to island'],
                ['always', 'Always visible'],
                ['active', 'During activity'],
                ['manual', 'Open manually'],
              ],
              'Use the Exavier mark to reopen your panel.'
            ) +
              prefSelect(
                'Compact view',
                'islandGlance',
                choices,
                'Choose what to see when the island is idle.'
              ) +
              prefToggle(
                'Show activity',
                'islandActivity',
                'Show music, timers and active AI sessions together. Select an activity to expand its controls.'
              ) +
              prefToggle('Expand on hover', 'islandHover', 'You can also click the readout to expand.') +
              prefRow('Open Dynamic Island', '', btn('Show', 'showIsland', '', 's', 'panel-top-open'))
          )
        ) +
        section('Color', list(colorSetting('islandColor', 'Island color'))) +
        section(
          'Island sections',
          sortableChoices('islandSections', islandOptions),
          'Arrange the tools that appear when expanded. Now playing appears when a media session is available.'
        )
      : '') +
    section('Dynamic Island', featureList(['notch'])) +
    section('Extensions', featureList([...islandOptions, 'notchGestures', 'notchLiveEqualizer']))
  );
}
function calendarSettings() {
  const c = S.calendar || {};
  let html = featureList(['notchCalendar']);
  if (!active('notchCalendar'))
    return (
      html +
      section(
        'One calendar',
        list(
          prefRow(
            'Read-only sync',
            'Use a Google Calendar iCal address, an iCloud sharing link or a local .ics file.',
            ''
          )
        )
      )
    );
  const busy = c.busy;
  const refresh = btn('Refresh', 'calendar', 'refresh', 's', 'refresh-cw', busy || !c.provider);
  const disconnect = btn('Disconnect', 'calendar', 'disconnect', 's');
  const last = c.last
    ? new Date(1000 * c.last).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })
    : 'Waiting for first refresh';
  if (c.connected)
    html += section(
      'Connected calendar',
      list(
        prefRow(
          c.provider || 'Saved connection',
          busy ? 'Refreshing…' : last,
          refresh + disconnect,
          'calendar-status'
        ) +
          (c.minutes
            ? prefRow(
                'Automatic refresh',
                `Every ${c.minutes === 1 ? 'minute' : c.minutes + ' minutes'} while Calendar is enabled.`,
                btn('Open', 'tool', 'notchCalendar', 's', 'calendar')
              )
            : '')
      )
    );
  if (c.error)
    html += `<div class="card calendar-warning" role="alert">${esc(c.error)}${c.last ? ' Showing the last successful refresh.' : ''}</div>`;
  if (c.skipped)
    html += `<p class="hint">${esc(c.skipped)} items or recurrence rules could not be displayed.</p>`;
  html += section(
    c.connected ? 'Replace calendar' : 'Connect a calendar',
    `<div class="card stack calendar-link">
   <label for="calendar-address"><strong>iCalendar address</strong></label>
   <div class="row wrap"><input data-persist type="password" id="calendar-address" autocomplete="off" maxlength="4096" spellcheck="false" placeholder="https:// or webcal://" aria-label="iCalendar address">
   ${btn(c.connected ? 'Replace' : 'Connect', 'calendar', 'connect', 'primary', '', busy)}</div>
   <p class="hint">Read only. The link is protected by Windows and left out of backups. Connecting a new calendar replaces the current one after a successful refresh.</p>
   <hr>
   <strong>Google Calendar</strong><p class="hint">On the web, open Settings and sharing for one calendar. Under Integrate calendar, copy the secret address in iCal format. Keep it private.</p>
   <strong>Apple Calendar</strong><p class="hint">Copy the link for a public iCloud calendar. Anyone with this link can read its events. For a private calendar, export a local file instead.</p>
   <hr>${prefRow('Local file', 'Choose an .ics export. Exavier reads changes saved to this file.', btn('Choose file', 'calendar', 'choose', 's', 'folder-open', busy))}
   </div>`,
    'Events appear in your local time. The calendar covers the previous 12 months and the next 18 months.'
  );
  return html;
}
function agentsSettings() {
  return (
    featureList(['notchAgents']) +
    (installed('notchAgents')
      ? `${section(
          'Local sources',
          list(
            providerNames
              .map((name, i) =>
                prefRow(
                  name,
                  [
                    'Session logs from CODEX_HOME or .codex, including reported limits.',
                    'Claude Code project logs with usage on assistant replies.',
                    'The local SQLite message database, opened read-only.',
                    'Local session events. Counts update when model metrics arrive.',
                    'Dated replies with token counts and message IDs in agent transcripts.',
                  ][i],
                  (active('notchAgents') && P.providers.includes(name)
                    ? tool('file-text', 'Use a specific ' + name + ' file', 'sourceFile', name)
                    : '') + toggle('provider', name, P.providers.includes(name), name),
                  'provider-pref',
                  providerMark(name, 23, 'settings')
                )
              )
              .join('')
          ),
          'Enable AI usage to read selected sources on this PC. The file button lets you choose one session log or database instead of automatic discovery.'
        )}
    ${
      Object.keys(P.providerFiles || {}).length
        ? section(
            'Selected files',
            list(
              Object.entries(P.providerFiles)
                .map(([name, path]) =>
                  prefRow(name, path.split(/[\\/]/).at(-1), btn('Use default', 'sourceAuto', name, 's'))
                )
                .join('')
            ),
            'A selected file replaces automatic discovery for that provider. File paths are excluded from backups.'
          )
        : ''
    }
    ${section(
      'Activity',
      list(
        prefToggle(
          'Show project names',
          'showProjects',
          'Display the project folder name when reported by the tool.'
        ) +
          prefToggle(
            'Notify on completion',
            'agentNotices',
            'Notify when a tracked agent finishes while Exavier is running.'
          ) +
          prefRow(
            'Usage history',
            "See today's sessions or compare 7 and 30 days. Expand a total for estimated and reported costs.",
            btn('View usage', 'tool', 'notchAgents', 's', 'chart-column', !active('notchAgents'))
          )
      )
    )}
    ${active('notchAgents') ? usageView(true) : ''}`
      : '')
  );
}
function rankedDevices(key, label) {
  const state = S.priorities?.[key],
    ranks = P[key];
  const options = (state?.devices || []).filter((d) => !ranks.some(([id]) => d.id === id));
  const controls =
    ranks.length >= 12
      ? '<span class="hint">12 of 12 devices</span>'
      : options.length
        ? select('rankDevice:' + key, 'Add ' + label.toLowerCase(), '', [
            ['', 'Add device…'],
            ...options.map((d) => [d.id, d.name]),
          ])
        : '<span class="hint">' +
          (!state ? 'Checking devices…' : ranks.length ? 'No more devices' : 'No connected devices') +
          '</span>';
  const rows = ranks
    .map(([id, name], i) => {
      const current = state?.devices.find((d) => d.id === id);
      const status = !state
        ? 'Checking…'
        : !current
          ? 'Disconnected'
          : state.current === id
            ? 'System default'
            : state.preferred === id
              ? 'Preferred'
              : 'Connected';
      return `<div class="layout-row audio-rank" data-key="${key}-${i}" draggable="true" data-sort="${key}" data-index="${i}">
      ${icon('grip-vertical', 14, 'muted')}<b class="muted">${i + 1}</b>
      <span class="grow">${esc(current?.name || name)}<small class="hint">${esc(status)}</small></span>
      ${tool('chevron-up', 'Move up', 'reorder', key + ':' + i + ':-1', '', 15, i === 0)}
      ${tool('chevron-down', 'Move down', 'reorder', key + ':' + i + ':1', '', 15, i === ranks.length - 1)}
      ${tool('x', 'Remove device', 'unrank', key + ':' + i, '', 14)}</div>`;
    })
    .join('');
  return list(prefRow(label, '', controls) + rows);
}
function prioritySettings() {
  if (!active('audioPriority')) return '';
  return section(
    'Device priority',
    `<div class="stack">
      ${rankedDevices('outputPriority', 'Outputs')}
      ${rankedDevices('inputPriority', 'Inputs')}
      ${S.priorities?.error ? `<p class="hint">${esc(S.priorities.error)}</p>` : ''}
      ${prefRow('Use preferred devices', 'Switch to the first connected device in each list.', btn('Apply now', 'applyRanks', '', 's', 'check', !P.outputPriority.length && !P.inputPriority.length))}
    </div>`,
    'Drag to rank devices. Automatic switching happens only when the highest available choice changes. Leave a list empty to keep using Windows defaults.'
  );
}
function soundSettings() {
  return (
    section(
      'Sound controls',
      featureList(['mixer', 'soundOutputSwitcher', 'audioPriority', 'micMute', 'music'])
    ) +
    (installed('music')
      ? section(
          'Now playing',
          list(
            prefSelect('Playback source', 'mediaSource', mediaSources()) +
              prefToggle(
                'Show artwork',
                'mediaArt',
                'Use the cover image shared by the player. Artwork is never downloaded separately.'
              ) +
              prefRow(
                'Spotify desktop',
                S.media.spotify
                  ? S.media.isSpotify
                    ? 'Connected through Windows. Playback controls follow Spotify.'
                    : 'Connected. Select Spotify only to control it here.'
                  : 'Start a track in Spotify. Its Windows media session connects automatically.',
                S.media.spotify
                  ? btn('Open', 'launch', 'spotify', 's')
                  : btn('Connect', 'connectSpotify', '', 's', '', !active('music'))
              ) +
              prefRow(
                'Spotify web player',
                'Open the web player and follow the current Windows media session. Browser controls depend on the site.',
                btn('Open web', 'openSpotifyWeb', '', 's', 'external-link', !active('music'))
              )
          ),
          'Spotify only keeps commands on the desktop player. Windows current follows the app selected by Windows.'
        )
      : '') +
    (installed('mixer')
      ? section(
          'Mixer style',
          list(
            prefSelect(
              'App controls',
              'mixerStyle',
              [
                ['compact', 'Compact rows'],
                ['icons', 'App icons'],
                ['detailed', 'Detailed'],
              ],
              'Detailed rows include output routing and pins.'
            )
          )
        )
      : '') +
    prioritySettings() +
    section(
      'Section order',
      list(orderRows('soundOrder', P.soundOrder)),
      'Drag to reorder. Choose which groups start expanded. You can also collapse groups in Sound.'
    ) +
    section(
      'Windows audio',
      list(
        prefRow(
          'Per-app routing',
          'Choose a separate output for a call, browser or music player.',
          btn('Volume mixer', 'launch', 'mixer', 's', 'external-link')
        ) +
          prefRow(
            'Sound devices',
            'Windows keeps separate default devices for communications.',
            btn('Sound settings', 'launch', 'sound', 's', 'external-link')
          )
      )
    )
  );
}
function keySettings() {
  const shortcuts = [
    ['trayShortcut', 'Toggle panel', true],
    ['quickShortcut', 'Quick panel', active('quickLauncher')],
    ['searchShortcut', 'Command bar', active('commandBar')],
    ['micShortcut', 'Toggle microphone mute', active('micMute')],
    ['switcherShortcut', 'App switcher', active('switcher')],
    ['radialShortcut', 'Radial menu', active('radialMenu')],
    ['layoutShortcut', 'Window layout', active('windowLayout')],
  ];
  return (
    section(
      'Global shortcuts',
      list(
        shortcuts
          .map(([key, title, enabled]) => {
            const recording = ui.recordKey === key;
            const desc = !enabled
              ? 'Install and enable the feature to use its shortcut.'
              : S.shortcuts[key] === false
                ? 'Shortcut unavailable. Choose another combination.'
                : '';
            return prefRow(
              title,
              desc,
              btn(
                recording ? 'Press keys…' : P[key] || 'Set shortcut',
                'record',
                key,
                'shortcut s ' + (recording ? 'recording' : ''),
                '',
                !enabled
              ) + tool('x', 'Clear shortcut', 'clearKey', key, '', 13, !P[key])
            );
          })
          .join('')
      ),
      'Select a shortcut, then press Ctrl or Alt with a letter, digit or Space. Escape cancels.'
    ) +
    section(
      'Inside the panel',
      list(
        prefRow('Switch section', '', '<kbd>Ctrl + 1–8</kbd>') +
          prefRow('Open Settings', '', '<kbd>Ctrl + ,</kbd>') +
          prefRow('Go back or hide the panel', '', '<kbd>Esc</kbd>')
      )
    )
  );
}
function backupSettings() {
  return (
    section(
      'Move your preferences',
      list(
        prefRow(
          'Export settings',
          'Save your layout, installed features, settings and shortcuts as JSON.',
          btn('Export…', 'exportPrefs', '', 's', 'download')
        ) +
          prefRow(
            'Import settings',
            'Review and replace your preferences with a saved backup.',
            btn('Import…', 'importPrefs', '', 's', 'upload')
          )
      ),
      'Backups exclude personal notes, snippets, scripts, copied text, session data and device access. Sensitive monitors stay off after import.'
    ) +
    section(
      'Reset',
      list(
        prefRow(
          'Restore default settings',
          'Your notes, snippets, teleprompter script and downloaded models are kept.',
          btn('Reset…', 'defaults', '', 's danger')
        )
      )
    )
  );
}
function readerSettings() {
  return (
    featureList(['teleprompter']) +
    (installed('teleprompter')
      ? section(
          'Reading',
          list(
            prefRange('Speed', 'readerWpm', 30, 450, 5, ' wpm') +
              prefRange('Font size', 'readerSize', 18, 96, 2, ' px') +
              prefToggle('Mirror text', 'mirror') +
              prefToggle('Keep reader on top', 'alwaysOnTop') +
              prefRow(
                'Script editor',
                'Edit text or import a script from a plain text file.',
                btn('Open editor', 'tool', 'teleprompter', 's', 'captions', !active('teleprompter'))
              )
          )
        ) + section('Offline word tracking', speechCard())
      : '')
  );
}
function settingsContent() {
  const page = ui.page;
  if (ui.settingsQuery.trim()) {
    const q = ui.settingsQuery.trim().toLowerCase();
    const matches = defs.filter((f) => [f.id, f.group, f.title, f.desc].join(' ').toLowerCase().includes(q));
    const category = pageList.filter((r) => r.join(' ').toLowerCase().includes(q));
    return `<h1>Search results</h1>${category.length ? section('Settings', `<div class="card flush list">${category.map(([id, i, name]) => item(i, name, '', 'page', id)).join('')}</div>`) : ''}
      ${featureGroups(matches, true)}${!matches.length && !category.length ? empty('search', 'No matches', 'Try “sound”, “layout” or “clipboard”.') : ''}`;
  }
  if (page === 'features') return featuresHub();
  if (page === 'permissions') return permissions();
  const itemPage = pageList.find((v) => v[0] === page);
  const title = `<h1>${esc(itemPage?.[2] || 'Settings')}</h1>`;
  let content = '';
  switch (page) {
    case 'general':
      content = general();
      break;
    case 'layout':
      content = layoutPage();
      break;
    case 'energy':
      content =
        featureList(['keepAwake', 'notchTimer', 'brightness', 'monitorPower']) +
        section(
          'Default behavior',
          list(
            prefToggle('Prevent display sleep', 'keepScreen', 'Applies while Keep awake is running.') +
              prefRange('Focus timer', 'timerMinutes', 1, 120, 1, ' min')
          )
        );
      break;
    case 'monitor':
      content =
        featureList(defs.filter((f) => f.group === 'Monitor').map((f) => f.id)) +
        section(
          'Readings',
          list(
            prefSelect('Refresh interval', 'monitorInterval', [
              [1, 'Every second'],
              [2, 'Every 2 seconds'],
              [5, 'Every 5 seconds'],
              [10, 'Every 10 seconds'],
            ]) +
              prefRange('Alert above', 'threshold', 25, 100, 5, '%') +
              prefRange('Sustained for', 'alertMinutes', 1, 60, 1, ' min')
          ),
          'Alerts apply to enabled CPU and memory readings.'
        );
      break;
    case 'sound':
      content = soundSettings();
      break;
    case 'island':
      content = islandSettings();
      break;
    case 'calendar':
      content = calendarSettings();
      break;
    case 'agents':
      content = agentsSettings();
      break;
    case 'keys':
      content = keySettings();
      break;
    case 'windows':
      content =
        section(
          'App windows',
          featureList(['switcher', 'windowLayout', 'quitApps']) +
            (active('switcher')
              ? list(
                  prefToggle(
                    'Live previews',
                    'livePreviews',
                    'Hover over a window in App switcher or move focus to it with Tab. Windows shows a temporary thumbnail beside the panel. No image is saved.'
                  )
                )
              : '')
        ) +
        section(
          'Mouse',
          featureList(['focusMouse', 'scrollSpeed', 'mouseAcceleration']) +
            (['focusMouse', 'scrollSpeed', 'mouseAcceleration'].some(active) ? mouseTools() : '')
        );
      break;
    case 'utilities':
      content =
        section(
          'Launcher favorites',
          sortableChoices(
            'favorites',
            defs.filter((f) => !['quickLauncher', 'commandBar', 'radialMenu'].includes(f.id)).map((f) => f.id)
          ),
          'The Quick panel shows all active favorites. The radial menu uses the first eight.'
        ) +
        section(
          'Utilities in the panel',
          list(orderRows('utilityOrder', orderedUtilities().filter(installed))) +
            btn('Choose features', 'page', 'features', '', 'layout-grid'),
          'Hide and reorder tools without uninstalling them.'
        ) +
        section('Tools', featureList(defs.filter((f) => f.group === 'Tools').map((f) => f.id)));
      break;
    case 'reader':
      content = readerSettings();
      break;
    case 'downloads':
      content = downloadsSettings();
      break;
    case 'files':
      content =
        section(
          'File conversion',
          featureList(['fileConverter', 'mediaTools', 'videoTools']) +
            (active('fileConverter')
              ? list(
                  prefRow(
                    'File converter',
                    'Local table and text conversion.',
                    btn('Open', 'tool', 'fileConverter', 's')
                  )
                )
              : '')
        ) +
        featureList(['clipboardHistory', 'pastePlain', 'autoClear', 'shelf', 'urlCleaner', 'textSnippets']) +
        section(
          'Clipboard',
          list(
            prefRange('History length', 'clipboardLimit', 5, 200, 5, ' items') +
              prefRange('Clear unchanged clipboard after', 'clearMinutes', 1, 120, 1, ' min')
          ),
          'History and shelf contents are cleared on exit. Notes and snippets remain on this PC.'
        );
      break;
    case 'backup':
      content = backupSettings();
      break;
    case 'about':
      content = `<div class="card stack empty"><div class="wordmark" style="width:60px">${MARK}</div><h1>Exavier</h1><div class="muted">Windows · v${esc((S.version || '1.0.0').replace(/^(\d+\.\d+)\.0$/, '$1'))}</div><p class="hint">An independent Rust port of Vorssaint utilities, with a Windows tray panel and desktop island.</p></div>
      ${section(
        'Open source',
        list(
          prefRow(
            'Vorssaint Utils',
            '© 2026 Vorssaint · GPL-3.0-or-later',
            btn('Source', 'launch', 'upstream', 's', 'external-link')
          ) +
            prefRow(
              'Exavier',
              'GPL-3.0-or-later · Includes Lucide icons.',
              btn('Notices', 'launch', 'licenses', 's', 'folder-open')
            )
        ),
        'Exavier is independently developed and distributed, with no affiliation to Vorssaint or Spotify.'
      )}`;
      break;
    default:
      content = featuresHub();
  }
  return title + content;
}
function settings() {
  return `<div class="settings">${sidebar()}<div class="settings-body"><div class="settings-inner stack enter">${settingsContent()}</div></div></div>`;
}
function pageFor(id) {
  if (pageList.some((p) => p[0] === id)) return id;
  if (id === 'notchAgents') return 'agents';
  if (id === 'notchCalendar') return 'calendar';
  if (id === 'videoTools') return 'downloads';
  if (id === 'teleprompter') return 'reader';
  if (id === 'music') return 'sound';
  if (id === 'notchTimer') return 'energy';
  if (id === 'textSnippets') return 'files';
  if (features[id])
    return {
      Windows: 'windows',
      'Mouse & keyboard': 'windows',
      'Clipboard & files': 'files',
      Sound: 'sound',
      Tools: 'utilities',
      'Energy & display': 'energy',
      'Dynamic Island': 'island',
      Monitor: 'monitor',
    }[features[id].group];
  return 'features';
}
function changePage(id) {
  ui.page = pageFor(id);
  ui.settingsQuery = '';
  ui.recordKey = '';
  ui.featureFilter = 'all';
  if (ui.page === 'reader') send('speechInfo');
  if (ui.page === 'agents' && active('notchAgents')) send('usage');
  if (ui.page === 'island') send('displays');
  if (ui.page === 'windows') send('mouse', { action: 'read' });
  render();
}
function moveItem(key, i, j) {
  const arr =
    key === 'utilityOrder'
      ? orderedUtilities().filter(installed)
      : key === 'islandSections'
        ? P[key].filter(installed)
        : [...P[key]];
  if (j < 0 || j >= arr.length || i < 0 || i >= arr.length || i === j) return;
  arr.splice(j, 0, arr.splice(i, 1)[0]);
  if (key === 'islandSections') arr.push(...P[key].filter((id) => !installed(id)));
  patch({ [key]: arr });
}
function replaceSet(ids, label) {
  const lost = P.installed.filter((id) => !ids.includes(id)).length;
  ask(
    label,
    'This will install ' +
      ids.length +
      ' features and remove ' +
      lost +
      ' from your current set. Active sessions for removed features will stop. Downloads and settings are kept.',
    ids.length ? 'Apply' : 'Uninstall',
    () => {
      const disabled = [
        ...new Set([...P.disabled, ...sensitive.filter((id) => !installed(id) || !ids.includes(id))]),
      ];
      patch({ installed: ids, disabled, showIntro: false });
      notice(ids.length + ' features installed');
    },
    !ids.length
  );
}
function settingClick(a, v) {
  switch (a) {
    case 'calendar': {
      if (v === 'disconnect') {
        ask(
          'Disconnect calendar?',
          'This removes the saved connection and the events shown in Exavier. Your original calendar is unchanged.',
          'Disconnect',
          () => send('calendar', { action: 'disconnect' }),
          true
        );
      } else if (v === 'connect') {
        const input = document.getElementById('calendar-address');
        const text = input?.value.trim();
        if (!text) {
          notice('Paste an iCalendar address first.', true);
          input?.focus();
          break;
        }
        input.value = '';
        send('calendar', { action: v, text });
      } else send('calendar', { action: v });
      break;
    }
    case 'dockIsland':
      patch({ islandDock: v });
      break;
    case 'page':
      changePage(v);
      break;
    case 'bundle':
      replaceSet(bundles[+v][3], 'Apply ' + bundles[+v][0] + '?');
      break;
    case 'bulk':
      replaceSet(
        v === 'none' ? [] : defs.filter((f) => f.id !== 'videoTools' || S.encoder.installed).map((f) => f.id),
        v === 'none' ? 'Uninstall every feature?' : 'Install all bundled features?'
      );
      break;
    case 'featureInfo': {
      const f = features[v];
      if (requiredTools(v)) {
        modal.innerHTML = `<div class="stack">${setupHelp(v)}${btn('Close', 'cancel')}</div>`;
        modal.showModal();
        break;
      }
      if (installed(v) && !active(v)) {
        enable(v);
        break;
      }
      modal.innerHTML = `<div class="stack"><div class="row"><span class="feature-icon lg">${icon(f.icon, 24)}</span><div><h2>${esc(f.title)}</h2><p class="hint">${esc(f.group)} · ${esc(f.energy)}</p></div></div>
        <p>${esc(f.desc)}</p><p class="hint">${esc((v === 'videoTools' ? 'The optional FFmpeg package is verified before installation.' : consentMessages[v]) || 'This feature is bundled for offline installation. Uninstalling stops it and preserves its settings.')}</p>
        <div class="buttons">${btn('Close', 'cancel')}${installed(v) ? btn('Settings', 'page', pageFor(v), '', 'settings') + btn('Open', 'tool', v, 'primary') : btn('Install', 'install', v, 'primary')}</div></div>`;
      modal.showModal();
      break;
    }
    case 'applyStyle':
      if (layoutStyles[v]) patch(layoutStyles[v]);
      break;
    case 'saveLayout': {
      const id = ui.temp.layoutName?.trim();
      if (!id) {
        notice('Give your layout a name.', true);
        app.querySelector('[data-k=layoutName]')?.focus();
        break;
      }
      const save = () => {
        send('layoutProfile', { action: 'save', id });
        ui.temp.layoutName = '';
        const field = app.querySelector('[data-k=layoutName]');
        if (field) field.value = '';
      };
      if (Object.hasOwn(P.layouts || {}, id))
        ask('Replace this layout?', id + ' will use your current appearance and layout.', 'Replace', save);
      else if (Object.keys(P.layouts || {}).length >= 8)
        notice('Remove or replace one of your eight saved layouts.', true);
      else save();
      break;
    }
    case 'loadLayout':
      send('layoutProfile', { action: 'load', id: v });
      break;
    case 'deleteLayout':
      ask(
        'Delete ' + v + '?',
        'The current panel will stay as it is.',
        'Delete',
        () => send('layoutProfile', { action: 'delete', id: v }),
        true
      );
      break;
    case 'accent':
      patch({ accent: v });
      break;
    case 'preferred':
      patch({ tab: v });
      send('show', { kind: 'panel', page: v });
      break;
    case 'reorder': {
      const [key, i, d] = v.split(':');
      moveItem(key, +i, +i + +d);
      break;
    }
    case 'applyRanks':
      send('priority');
      break;
    case 'unrank': {
      const [key, index] = v.split(':');
      patch({ [key]: P[key].filter((_, i) => i !== Number(index)) });
      break;
    }
    case 'removeOrder': {
      const [key, id] = v.split(':');
      patch({ [key]: P[key].filter((x) => x !== id) });
      break;
    }
    case 'showUtility':
      patch({ hideTools: flip(P.hideTools, v) });
      break;
    case 'section':
      patch({ hidden: flip(P.hidden, v) });
      break;
    case 'sourceFile':
      send('sourceFile', { id: v, action: 'choose' });
      break;
    case 'sourceAuto':
      send('sourceFile', { id: v, action: 'clear' });
      break;
    case 'provider':
      patch({ providers: flip(P.providers, v) });
      break;
    case 'resetLayout':
      patch({
        order: Object.keys(sections),
        hidden: [],
        tab: 'system',
        width: 316,
        compact: true,
        textScale: 100,
        maxHeight: 0,
        tabLabels: false,
        bottomTabs: false,
        anchor: 'tray',
        position: null,
        startupTab: '',
        hideTools: [],
        utilityOrder: [],
        soundOrder: ['player', 'devices', 'apps'],
        soundFolded: ['devices'],
        mixerStyle: 'compact',
      });
      break;
    case 'resetPosition':
      patch({ position: null, anchor: 'tray' });
      send('resetPosition');
      break;
    case 'startup':
      send('startup', { enable: !S.startup });
      break;
    case 'record':
      ui.recordKey = ui.recordKey === v ? '' : v;
      render();
      break;
    case 'clearKey':
      ui.recordKey = '';
      patch({ [v]: '' });
      break;
    case 'defaults':
      ask(
        'Reset settings?',
        'This returns all shortcuts, features and layouts to their defaults. Personal documents are kept.',
        'Reset',
        () => send('defaults'),
        true
      );
      break;
    case 'exportPrefs':
      send('exportPrefs');
      break;
    case 'importPrefs':
      ask(
        'Replace settings?',
        'Choose an Exavier JSON file to restore. This will replace your current layout and may stop active features.',
        'Choose file…',
        () => send('importPrefs')
      );
      break;
    default:
      return false;
  }
  return true;
}
