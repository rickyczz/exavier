// SPDX-License-Identifier: GPL-3.0-or-later
const flip = (list, id) => (list.includes(id) ? list.filter((v) => v !== id) : [...list, id]);
let suspended = false,
  clockHandle,
  renderFrame,
  dragged,
  levelTime = 0;
function schedulePaint() {
  if (suspended || renderFrame) return;
  renderFrame = requestAnimationFrame(() => {
    renderFrame = 0;
    if (!suspended && !dragged) render();
  });
}
function updateClock() {
  clearInterval(clockHandle);
  if (!suspended && ['panel', 'island'].includes(S.kind)) clockHandle = setInterval(paintClock, 500);
}
function tab(id, save = true) {
  ui.detail = '';
  ui.sub = '';
  ui.query = '';
  ui.tab = id;
  if (save && P.tab !== id) patch({ tab: id });
  else render();
}
function route(page, init = false) {
  suspended = false;
  updateClock();
  lastSize = '';
  if (modal.open) modal.close();
  ui.recordKey = '';
  if (S.kind === 'settings') {
    changePage(page || ui.page || 'features');
  } else if (S.kind === 'panel') {
    if (page && Object.hasOwn(sections, page)) {
      tab(page, false);
      return;
    }
    if (page.startsWith('note/')) {
      ui.note = clamp(page.slice(5), 0, S.lib.notes.length - 1);
      showTool('scratchpad');
      return;
    }
    if (page && features[page]) {
      showTool(page);
      return;
    }
    if (P.startupTab && visibleTabs().includes(P.startupTab)) {
      tab(P.startupTab, false);
      return;
    }
    if (init) ui.tab = P.tab;
    if (ui.detail && ['windowLayout', 'switcher', 'quitApps'].includes(ui.detail)) send('windows');
    if (ui.detail === 'notchDownloads') send('downloads');
    if (ui.detail === 'uninstaller' && active('uninstaller')) send('programs');
    render();
  } else if (S.kind === 'command') {
    ui.page = page || 'commandBar';
    ui.query = '';
    ui.searchIndex = 0;
    prevRoute = '';
    render();
  } else if (S.kind === 'island') {
    if (page) {
      openIsland(page === 'open' ? '' : page);
      return;
    }
    ui.islandOpen = false;
    render();
  } else if (S.kind === 'reader') {
    loadReader(page || 'manual');
    render();
  }
}
function sample(s) {
  for (const [key, value] of Object.entries({
    cpu: s.cpu,
    gpu: s.gpu,
    memory: s.memory,
    battery: s.power?.battery,
    up: s.network?.up,
    down: s.network?.down,
  })) {
    if (!known(value)) continue;
    const series = (S.history[key] ??= []);
    series.push(value);
    if (series.length > 72) series.shift();
  }
}
function receive(m) {
  if (!m || typeof m !== 'object') return;
  switch (m.type) {
    case 'init': {
      Object.assign(S, m.data);
      S.kind = m.kind;
      S.prefs = P = m.prefs;
      S.lib = m.lib;
      S.timers.received = now();
      if (S.media.playing) S.media.received = now();
      document.body.dataset.kind = S.kind;
      sample(S.stats);
      applyTheme();
      route(m.page || '', true);
      send('painted');
      break;
    }
    case 'islandPreview':
      if (S.kind === 'island') previewIsland(m.width);
      break;
    case 'show':
      route(m.page || '');
      break;
    case 'blur':
      if (S.kind === 'island' && !ui.pinnedIsland && !modal.open) {
        document.activeElement?.blur();
        leaveIsland();
      }
      break;
    case 'hidden':
      stopWindowPreview();
      const secret = document.getElementById('calendar-address');
      if (secret) secret.value = '';
      suspended = true;
      updateClock();
      held = null;
      ui.recordKey = '';
      clearTimeout(openTimer);
      clearTimeout(closeTimer);
      if (S.kind === 'reader') {
        stopReader();
        R.allowed = false;
      }
      if (S.kind === 'island') {
        ui.previewWidth = null;
        delete ui.temp.livePlayer;
        ui.islandOpen = false;
        ui.pinnedIsland = false;
      }
      if (modal.open) modal.close();
      document.activeElement?.blur();
      break;
    case 'prefs': {
      const prev = P;
      P = S.prefs = m.prefs;
      if (prev.tab !== P.tab) {
        ui.tab = P.tab;
        ui.detail = '';
      }
      if (!active('screenOCR')) {
        delete ui.temp.ocr;
        delete ui.temp.ocrBusy;
      }
      if (!active('clipboardHistory')) S.clipboard = [];
      if (!active('notchAgents')) S.usage = [];
      if (!active('mediaTools') && ui.temp.image) {
        URL.revokeObjectURL(ui.temp.image.url);
        delete ui.temp.image;
      }
      if (S.kind === 'command' && !active(ui.page)) send('hide');
      if (S.kind === 'reader' && !active('teleprompter')) stopReader();
      applyTheme();
      if (!suspended) render();
      break;
    }
    case 'calendarMonth':
      if (active('notchCalendar') && ui.temp.calendarRequest === m.value.revision + '-' + m.value.key) {
        ui.temp.calendarData = m.value;
        schedulePaint();
      }
      break;
    case 'data': {
      const { key, value } = m;
      if (key === 'calendar' && value.revision !== S.calendar?.revision) {
        delete ui.temp.calendarData;
        delete ui.temp.calendarRequest;
      }
      if (key === 'stats') sample(value);
      if (key === 'timers') value.received = now();
      if (key === 'media' && !Object.hasOwn(value, 'art') && value.available && P.mediaArt)
        value.art = S.media.art;
      if (key === 'windows') stopWindowPreview();
      S[key] = value;
      if (
        key === 'stats' &&
        !(
          S.kind === 'island' &&
          (ui.islandOpen
            ? ['monitorCPU', 'monitorNetwork'].includes(ui.island)
            : ['system', 'network'].includes(P.islandGlance))
        ) &&
        !(
          S.kind === 'panel' &&
          (['system', 'disk', 'network', 'power'].includes(ui.tab) ||
            ui.detail.startsWith('monitor') ||
            ui.detail === 'cleaner')
        )
      )
        return;
      if (
        key === 'audio' &&
        !(S.kind === 'island' && (ui.islandOpen ? ui.island === 'mixer' : P.islandGlance === 'volume')) &&
        !(
          S.kind === 'panel' &&
          (ui.tab === 'mixer' || ['mixer', 'micMute', 'soundOutputSwitcher'].includes(ui.detail))
        )
      )
        return;
      if (
        key === 'media' &&
        !(
          S.kind === 'island' ||
          (S.kind === 'settings' && ui.page === 'sound') ||
          (S.kind === 'panel' && (ui.tab === 'mixer' || ui.detail === 'music'))
        )
      )
        return;
      if (S.kind !== 'reader') schedulePaint();
      break;
    }
    case 'library':
      S.lib[m.id] = m.value;
      if (S.kind === 'reader' && m.id === 'script') loadReader(R.mode);
      if (S.kind !== 'reader' || m.id === 'script') schedulePaint();
      break;
    case 'notice':
      if (m.error && ui.temp.ocrBusy) {
        ui.temp.ocrBusy = false;
        schedulePaint();
      }
      notice(m.message, m.error);
      break;
    case 'ocr':
      if (m.value.languages) {
        ui.temp.languages = m.value.languages;
      } else {
        ui.temp.ocrBusy = false;
        ui.temp.ocr = m.value;
      }
      schedulePaint();
      break;
    case 'level':
      drawLevel(m.value);
      break;
    case 'voice':
      onVoice(m.value);
      break;
    case 'text':
      if (m.id === 'script') replaceScript(m.text);
      break;
    case 'clipboardText':
      if (m.id === 'url') {
        ui.temp.url = m.text;
        render();
      }
      if (m.id === 'shelf') send('shelf', { action: 'add', text: m.text });
      if (m.id === 'snippet' && ui.temp.pendingSnippet) {
        copyResult(expandSnippet(ui.temp.pendingSnippet, m.text));
        delete ui.temp.pendingSnippet;
      }
      break;
  }
}
function copyResult(text) {
  if (!text) {
    notice('There is no text to copy.', true);
    return;
  }
  send('copy', { text });
  if (S.kind === 'command') send('hide');
}
function replaceScript(s) {
  const change = () => {
    saveLib('script', s);
    if (S.kind === 'panel') showTool('teleprompter');
    else send('show', { kind: 'panel', page: 'teleprompter' });
  };
  if (S.lib.script && S.lib.script !== s)
    ask(
      'Replace the current script?',
      'The existing script in the reader will be replaced. Any saved files are unchanged.',
      'Replace',
      change,
      true
    );
  else change();
}
function handleToolAction(a, v) {
  const [cmd, index] = v.split(':');
  const n = +v;
  const note = () => noteList()[ui.note];
  switch (a) {
    case 'selectDay': {
      const when = new Date(v + 'T12:00:00'),
        now = new Date();
      ui.dayOffset = (when.getFullYear() - now.getFullYear()) * 12 + when.getMonth() - now.getMonth();
      ui.temp.selectedDay = v;
      render();
      break;
    }
    case 'convertFile':
      send('convertFile', { id: cmd, action: index });
      break;
    case 'month':
      delete ui.temp.selectedDay;
      ui.dayOffset = n ? clamp(ui.dayOffset + n, -1200, 1200) : 0;
      render();
      break;
    case 'morePrograms':
      ui.temp.appLimit = (ui.temp.appLimit || 30) + 30;
      render();
      break;
    case 'appSort':
      ui.temp.appSort = v;
      render();
      break;
    case 'programs':
    case 'windows':
    case 'displays':
    case 'peripherals':
    case 'accessories':
    case 'downloads':
    case 'pick':
      send(a);
      break;
    case 'reveal':
    case 'volume':
      send(a, { index: n });
      break;
    case 'arrange':
      ui.layout = v;
      showTool('windowLayout');
      break;
    case 'window': {
      const perform = () => send('window', { action: cmd, id: index });
      if (cmd === 'close')
        ask(
          'Close this window?',
          S.windows.find((w) => w.id === index)?.title ||
            'If the app asks about your work, save it before closing.',
          'Close window',
          perform,
          true
        );
      else perform();
      break;
    }
    case 'acceleration':
      send('mouse', { action: 'acceleration', value: !S.device.acceleration });
      break;
    case 'readClip':
      send('readClip', { id: v });
      break;
    case 'copyClip':
      copyResult(S.clipboard[n]?.text);
      break;
    case 'shelf':
    case 'clip': {
      const perform = () => send(a, { action: cmd, index: Number(index) || 0 });
      if (cmd === 'clear')
        ask(
          a === 'clip' ? 'Clear clipboard history?' : 'Clear shelf?',
          a === 'clip'
            ? 'Clear all saved text, including pins. The current Windows clipboard is unchanged.'
            : 'Only references will be removed. Your files stay where they are.',
          'Clear',
          perform,
          true
        );
      else perform();
      break;
    }
    case 'resetURL':
      ui.temp.url = '';
      render();
      break;
    case 'newNote':
      if (S.lib.notes.length >= 128) return notice('Your notebook holds up to 128 notes.', true);
      ui.note = S.lib.notes.length;
      ui.sub = '';
      saveLib('notes', [...S.lib.notes, { title: '', text: '' }]);
      render();
      app.querySelector('[data-k=noteTitle]')?.focus();
      break;
    case 'deleteNote':
      ask(
        'Delete this note?',
        note().title || 'This local note will be permanently deleted.',
        'Delete',
        () => {
          saveLib(
            'notes',
            S.lib.notes.filter((_, i) => i !== ui.note)
          );
          ui.note = Math.max(0, ui.note - 1);
          ui.sub = '';
          render();
        },
        true
      );
      break;
    case 'preview':
      ui.sub = ui.sub === 'preview' ? '' : 'preview';
      render();
      break;
    case 'copyNote':
      copyResult(note().text);
      break;
    case 'saveNote':
      send('saveText', { text: note().text });
      break;
    case 'promptNote':
      replaceScript(note().text);
      break;
    case 'openNote':
      send('show', { kind: 'panel', page: 'note/' + v });
      break;
    case 'editSnippet':
      ui.snippet = n;
      ui.temp.snippet = { ...(S.lib.snippets[n] || { title: '', text: '' }) };
      render();
      app.querySelector('[data-k=trigger]')?.focus();
      break;
    case 'cancelSnippet':
      delete ui.temp.snippet;
      render();
      break;
    case 'saveSnippet': {
      const s = ui.temp.snippet;
      s.title = s.title.trim();
      if (!s.title || !s.text.trim()) return notice('Add a name and text for this snippet.', true);
      const items = [...S.lib.snippets];
      items[ui.snippet < 0 ? items.length : ui.snippet] = s;
      if (items.length > 512) return notice('You can store up to 512 snippets.', true);
      saveLib('snippets', items);
      delete ui.temp.snippet;
      ui.query = '';
      render();
      break;
    }
    case 'deleteSnippet':
      ask(
        'Delete snippet?',
        S.lib.snippets[n].title,
        'Delete',
        () => {
          saveLib(
            'snippets',
            S.lib.snippets.filter((_, i) => i !== n)
          );
          render();
        },
        true
      );
      break;
    case 'placeholder': {
      const el = app.querySelector('[data-k=snippetText]');
      el.setRangeText('{{' + v + '}}', el.selectionStart, el.selectionEnd, 'end');
      ui.temp.snippet.text = el.value;
      el.focus();
      break;
    }
    case 'insertSnippet': {
      const value = S.lib.snippets[n]?.text || '';
      if (/\{\{clipboard\}\}/i.test(value)) {
        ui.temp.pendingSnippet = value;
        send('readClip', { id: 'snippet' });
      } else copyResult(expandSnippet(value));
      break;
    }
    case 'ocr':
      recognizeText(v);
      break;
    case 'copyOCR':
      copyResult(ui.temp.ocr?.text);
      break;
    case 'ocrNote': {
      if (S.lib.notes.length >= 128) return notice('Your notebook holds up to 128 notes.', true);
      ui.note = S.lib.notes.length;
      saveLib('notes', [...S.lib.notes, { title: 'Screen text', text: ui.temp.ocr.text }]);
      showTool('scratchpad');
      break;
    }
    case 'clearOCR':
      delete ui.temp.ocr;
      render();
      break;
    case 'imagePick':
      app.querySelector('#fileImage')?.click();
      break;
    case 'exportImage':
      exportImage();
      break;
    case 'reader':
      send('show', { kind: 'reader', page: v });
      break;
    case 'importScript':
      send('loadText', { id: 'script' });
      break;
    case 'exportScript':
      send('saveText', { text: S.lib.script });
      break;
    case 'clearScript':
      replaceScript('');
      break;
    case 'encoder':
      encoderAction(v);
      break;
    case 'convertVideo': {
      const cfg = videoOptions();
      if (cmd === 'cancel') {
        send('video', { action: 'cancel' });
        return;
      }
      send('video', { action: 'convert', ...cfg });
      break;
    }
    case 'videoMute':
      videoOptions().mute = !videoOptions().mute;
      render();
      break;
    case 'speech':
      if (v === 'remove')
        ask(
          'Remove word tracking?',
          'Delete the downloaded English model and runtime. Your script and other reading modes will stay available.',
          'Remove',
          () => send('speech', { action: v }),
          true
        );
      else send('speech', { action: v });
      break;
    case 'editReader':
      stopReader();
      send('hide');
      send('show', { kind: 'panel', page: 'teleprompter' });
      break;
    case 'readPlay':
      readPlay();
      break;
    case 'readStep':
      readSeek(R.index + n);
      break;
    case 'readSeek':
      readSeek(n);
      break;
    case 'adjustReader':
      patch({
        [cmd]: clamp(P[cmd] + Number(index), cmd === 'readerSize' ? 18 : 30, cmd === 'readerSize' ? 96 : 450),
      });
      break;
    case 'moreIsland':
      moreIsland();
      break;
    case 'islandTab':
    case 'openIsland':
      openIsland(v);
      break;
    case 'pinIsland':
      ui.pinnedIsland = !ui.pinnedIsland;
      render();
      break;
    case 'collapseIsland':
      collapseIsland();
      break;
    default:
      return false;
  }
  return true;
}

function clickAction(a, v) {
  if (a === 'confirm') {
    const then = askConfirm;
    askConfirm = null;
    modal.close();
    modal.replaceChildren();
    then?.();
    return;
  }
  if (modal.open) {
    modal.close();
    modal.replaceChildren();
    askConfirm = null;
  }
  switch (a) {
    case 'cancel':
      break;
    case 'hide':
    case 'quit':
    case 'netReset':
    case 'refreshMedia':
    case 'usage':
    case 'awake':
      send(a);
      break;
    case 'settings':
      openSettings(v);
      break;
    case 'showPanel':
      send('show', { kind: 'panel' });
      break;
    case 'showIsland':
      send('show', { kind: 'island', page: 'open' });
      break;
    case 'launch':
      send('launch', { id: v });
      if (S.kind === 'command') send('hide');
      break;
    case 'copy':
    case 'copyResult':
      copyResult(v);
      break;
    case 'tab':
      tab(v);
      break;
    case 'toggle':
      patch({ [v]: !P[v] });
      break;
    case 'dismissIntro':
      patch({ showIntro: false });
      break;
    case 'back':
      ui.detail = '';
      ui.sub = '';
      ui.query = '';
      render();
      break;
    case 'expand':
      if (ui.expanded.has(v)) ui.expanded.delete(v);
      else ui.expanded.add(v);
      render();
      break;
    case 'tool':
      showTool(v);
      break;
    case 'enable':
      enable(v);
      break;
    case 'addRequirement': {
      const [extension, id] = v.split(':');
      if (!requiredTools(extension)?.[1].includes(id)) break;
      const add = {
        installed: Array.from(new Set([...P.installed, id])),
        disabled: P.disabled.filter((key) => key !== id),
      };
      if (id === 'music' && !P.islandSections.includes('music'))
        add.islandSections = [...P.islandSections, 'music'];
      patch(add);
      notice(features[id].title + ' enabled');
      break;
    }
    case 'install':
      install(v);
      break;
    case 'paint': {
      const [key, value] = v.split(':');
      if (['panelColor', 'islandColor'].includes(key)) patch({ [key]: value });
      break;
    }
    case 'segment': {
      const [key, id] = v.split(':');
      if (key === 'theme')
        patch(id === 'solid' ? { panelColor: P.panelColor || '#000000' } : { theme: id, panelColor: '' });
      else if (key === 'usagePeriod') patch({ usagePeriod: id });
      else if (key === 'timer') send('timer', { action: id });
      else if (key === 'hub') changePage(id);
      else if (key === 'featureFilter') {
        ui.featureFilter = id;
        render();
      } else if (key === 'mode') {
        ui.temp.mode = id;
        render();
      }
      break;
    }
    case 'media': {
      const value =
        v === 'shuffle'
          ? S.media.shuffle
            ? 0
            : 1
          : v === 'repeat'
            ? ({ none: 1, all: 2, one: 0 }[S.media.repeat] ?? 1)
            : 0;
      send('media', { action: v, value, source: S.media.sourceId });
      break;
    }
    case 'openSpotifyWeb':
      if (!active('music')) return showTool('music');
      send('launch', { id: 'spotifyWeb', action: 'connect' });
      break;
    case 'connectSpotify':
      if (!active('music')) return showTool('music');
      send('launch', { id: 'spotify', action: 'connect' });
      break;
    case 'timer':
      send(a, { action: v });
      break;
    case 'sessionCount':
      ui.temp.daySessionCount = v === 'more' ? (ui.temp.daySessionCount || 4) + 8 : 4;
      render();
      break;
    case 'chooseSource':
      sourcePicker(v);
      break;
    case 'source':
      ui.temp.daySessionCount = 4;
      ui.agent = v;
      render();
      app.querySelector('.source-trigger')?.focus({ preventScroll: true });
      break;
    case 'presetTimer':
      patch({ timerMinutes: +v });
      break;
    case 'foldSound':
      patch({ soundFolded: flip(P.soundFolded, v) });
      break;
    case 'mute':
      send('audio', { action: 'mute', target: v });
      break;
    case 'resetLevel':
      send('audio', { action: 'level', target: v, value: 100 });
      break;
    case 'pinMixer':
      patch({ mixerPins: flip(P.mixerPins, v) });
      break;
    default:
      if (!settingClick(a, v)) handleToolAction(a, v);
  }
}
document.addEventListener('click', (e) => {
  const el = e.target.closest('[data-a]');
  if (el && !el.disabled) clickAction(el.dataset.a, el.dataset.v || '');
});
let pendingWindowPreview = null,
  previewedWindow = '';
function stopWindowPreview() {
  clearTimeout(pendingWindowPreview);
  pendingWindowPreview = null;
  if (previewedWindow) {
    previewedWindow = '';
    send('windowPreview', { id: '' });
  }
}
function requestWindowPreview(e) {
  if (S.kind !== 'panel' || ui.detail !== 'switcher' || !P.livePreviews || !active('switcher')) return;
  const row = e.target.closest('[data-window-preview]');
  if (!row || (e.relatedTarget instanceof Node && row.contains(e.relatedTarget))) return;
  if (e.type === 'focusin' && !e.target.matches(':focus-visible')) return;
  stopWindowPreview();
  pendingWindowPreview = setTimeout(() => {
    pendingWindowPreview = null;
    if (
      suspended ||
      !row.isConnected ||
      modal.open ||
      !P.livePreviews ||
      !active('switcher') ||
      !row.matches(':hover,:focus-within') ||
      !row.dataset.windowPreview
    )
      return;
    previewedWindow = row.dataset.windowPreview;
    send('windowPreview', { id: previewedWindow });
  }, 220);
}
function leaveWindowRow(e) {
  const row = e.target.closest('[data-window-preview]');
  if (row && (!(e.relatedTarget instanceof Node) || !row.contains(e.relatedTarget))) stopWindowPreview();
}
app.addEventListener('pointerover', requestWindowPreview);
app.addEventListener('pointerout', leaveWindowRow);
app.addEventListener('focusin', requestWindowPreview);
app.addEventListener('focusout', leaveWindowRow);
app.addEventListener('scroll', stopWindowPreview, true);
window.addEventListener('blur', stopWindowPreview);
document.addEventListener('pointerdown', (e) => {
  stopWindowPreview();
  if (e.button !== 0) return;
  if (e.target.matches('input[type=range]')) held = e.target;
  if (e.target.closest('[data-drag]') && !e.target.closest('button,select,input,label,textarea,[data-a]')) {
    e.preventDefault();
    send('drag');
  }
  if (ui.recordKey && !e.target.closest('[data-a="record"]')) {
    ui.recordKey = '';
    render();
  }
});
for (const name of ['pointerup', 'pointercancel', 'lostpointercapture'])
  window.addEventListener(name, () => {
    held = null;
  });
document.addEventListener('input', (e) => {
  const el = e.target,
    key = el.dataset.k,
    v = el.value;
  if (!key) return;
  const n = Number(v);
  if (el.type === 'color' && key.startsWith('pref:')) {
    const k = key.slice(5);
    if (k === 'panelColor' || k === 'accent') {
      P[k] = v;
      applyTheme();
    }
    const label = el.closest('.custom-paint');
    if (label) label.style.setProperty('--paint', v);
    const example = app.querySelector('.island-example');
    if (k === 'islandColor' && example) {
      example.style.backgroundColor = v;
      example.style.color = solidInk(v);
    }
    return;
  }
  if (el.type === 'range') {
    const pct = ((n - el.min) / (el.max - el.min)) * 100;
    el.style.setProperty('--fill', pct + '%');
    const output = el.parentElement.querySelector('output');
    if (output) output.textContent = v + (output.dataset.unit ?? '%');
    if (key.startsWith('volume:') && performance.now() - levelTime > 55) {
      levelTime = performance.now();
      send('audio', { target: key.slice(7), action: 'level', value: n });
    }
    if (key === 'seek') el.parentElement.querySelector('[data-pos]').textContent = clockTime(n, false);
    if (key === 'readPos') readSeek(n);
    if (key === 'pref:islandWidth') {
      sizeExample(n);
      send('islandPreview', { width: n });
    }
    return;
  }
  switch (key) {
    case 'query':
    case 'windowFilter':
    case 'settingsQuery':
      if (key === 'windowFilter') stopWindowPreview();
      ui[key] = v;
      ui.searchIndex = 0;
      render();
      if (key === 'query' && S.kind === 'command') app.querySelector('.command-scroll').scrollTop = 0;
      if (key === 'settingsQuery') app.querySelector('.settings-body').scrollTop = 0;
      break;
    case 'layoutName':
      ui.temp.layoutName = v;
      break;
    case 'url':
      ui.temp.url = v;
      render();
      break;
    case 'ocrText':
      ui.temp.ocr.text = v;
      break;
    case 'imageWidth':
      if (ui.temp.image) ui.temp.image.target = clamp(n, 1, 8192);
      break;
    case 'trigger':
      ui.temp.snippet.title = v;
      break;
    case 'snippetText':
      ui.temp.snippet.text = v;
      break;
    case 'noteText':
    case 'noteTitle': {
      const arr = [...noteList()];
      arr[ui.note] = { ...arr[ui.note], [key === 'noteTitle' ? 'title' : 'text']: v };
      saveLib('notes', arr);
      if (key === 'noteTitle') render();
      break;
    }
    case 'script': {
      saveLib('script', v);
      app.querySelector('[data-script-info]').textContent = scriptInfo();
      app.querySelector('[data-a=reader]').disabled =
        !scriptCount() || (ui.temp.mode === 'words' && !S.speech?.installed);
      break;
    }
  }
});
document.addEventListener('change', (e) => {
  const el = e.target,
    key = el.dataset.k,
    v = el.value;
  if (el.id === 'fileImage') {
    loadImage(el.files[0]).catch((err) => notice(err.message || 'Unable to read this image.', true));
    el.value = '';
    return;
  }
  if (!key) return;
  const n = Number(v),
    i = key.indexOf(':'),
    k = i < 0 ? key : key.slice(0, i),
    id = key.slice(i + 1);
  switch (k) {
    case 'convertFrom':
    case 'convertTo':
      ui.temp[k] = v;
      if (k === 'convertFrom') delete ui.temp.convertTo;
      if (!S.conversion?.busy) S.conversion = {};
      render();
      break;
    case 'pref': {
      const numeric = typeof P[id] === 'number';
      const val =
        numeric && el.type === 'number'
          ? Math.round(clamp(v === '' ? P[id] : n, +el.min, +el.max))
          : numeric
            ? n
            : v;
      if (el.type === 'number') el.value = val;
      if (id === 'islandWidth') send('islandPreview', { width: n, commit: true });
      patch(id === 'anchor' ? { anchor: val, position: null, rememberPosition: false } : { [id]: val });
      break;
    }
    case 'rankDevice': {
      const device = S.priorities?.[id]?.devices.find((d) => d.id === v);
      if (device && P[id].length < 12 && !P[id].some(([key]) => key === v)) {
        el.selectedIndex = 0;
        patch({ [id]: [...P[id], [device.id, device.name]] });
      }
      break;
    }
    case 'add':
      if (v && !P[id].includes(v)) {
        el.selectedIndex = 0;
        patch({ [id]: [...P[id], v] });
      }
      break;
    case 'page':
      changePage(v);
      break;
    case 'windowDisplay':
      stopWindowPreview();
      ui.windowDisplay = v;
      ui.layout = '';
      render();
      break;
    case 'layout':
      ui.layout = v;
      render();
      break;
    case 'note':
      ui.note = n;
      ui.sub = '';
      render();
      break;

    case 'video': {
      const cfg = videoOptions();
      cfg[id] = id === 'format' ? v : Math.round(clamp(n, Number(el.min) || 0, Number(el.max) || 86400));
      if (id === 'format' && v === 'gif') {
        cfg.width = Math.min(854, cfg.width);
        cfg.seconds = clamp(cfg.seconds || 10, 1, 60);
      }
      if (el.type === 'number') el.value = cfg[id];
      render();
      break;
    }
    case 'ocrLanguage':
      ui.temp.ocrLanguage = v;
      break;
    case 'imageFormat':
      ui.temp.image.format = v;
      break;
    case 'imageWidth':
      el.value = ui.temp.image.target;
      break;
    case 'route':
      send('audio', { target: id, action: 'route', value: v });
      el.blur();
      break;
    case 'device':
      send('audio', { target: v, action: 'device' });
      el.blur();
      break;
    case 'volume':
      send('audio', { target: id, action: 'level', value: n });
      break;
    case 'seek':
      send('media', { action: 'seek', value: n, source: S.media.sourceId });
      S.media.pos = n;
      S.media.received = now();
      el.blur();
      break;
    case 'brightness':
      send('brightness', { index: Number(id), value: n });
      break;
    case 'scrollLines':
      send('mouse', { action: 'lines', value: n });
      break;
  }
});
document.addEventListener('dragstart', (e) => {
  const el = e.target.closest('[data-sort]');
  if (!el) return;
  dragged = el;
  e.dataTransfer.setData('text/plain', el.dataset.key);
  e.dataTransfer.effectAllowed = 'move';
});
function shelfDrop() {
  return (
    S.kind === 'panel' && ui.detail === 'shelf' && active('shelf') && !modal.open && !dragged && !suspended
  );
}
document.addEventListener('dragleave', (e) => {
  if (!e.relatedTarget) app.querySelector('[data-shelf-drop]')?.classList.remove('over');
});
document.addEventListener('dragover', (e) => {
  if (shelfDrop()) {
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
    app.querySelector('[data-shelf-drop]')?.classList.add('over');
    return;
  }
  const el = e.target.closest('[data-sort]');
  if (!dragged || el?.dataset.sort !== dragged.dataset.sort) return;
  e.preventDefault();
  e.dataTransfer.dropEffect = 'move';
  for (const node of app.querySelectorAll('.drag-over')) node.classList.remove('drag-over');
  if (el !== dragged) el.classList.add('drag-over');
});
function endDrag() {
  dragged = null;
  for (const n of app.querySelectorAll('.drag-over')) n.classList.remove('drag-over');
}
document.addEventListener('dragend', endDrag);
document.addEventListener('drop', (e) => {
  e.preventDefault();
  if (shelfDrop()) {
    app.querySelector('[data-shelf-drop]')?.classList.remove('over');
    const transfer = e.dataTransfer;
    if (transfer.files.length) {
      const files = Array.from(transfer.files).slice(0, 60);
      if (!bridge?.postMessageWithAdditionalObjects)
        return notice('Use Add file to choose a file on this version of WebView2.', true);
      bridge.postMessageWithAdditionalObjects({ type: 'shelfFiles' }, files);
      return;
    }
    const text = transfer.getData('text/plain') || transfer.getData('text/uri-list');
    if (text.trim()) send('shelf', { action: 'add', text });
    return;
  }
  const el = e.target.closest('[data-sort]'),
    start = dragged;
  endDrag();
  if (start && el && el.dataset.sort === start.dataset.sort)
    moveItem(el.dataset.sort, +start.dataset.index, +el.dataset.index);
});
app.addEventListener('mouseenter', () => {
  clearTimeout(closeTimer);
  if (S.kind === 'island' && !ui.islandOpen && P.islandHover && performance.now() > islandHold) {
    clearTimeout(openTimer);
    openTimer = setTimeout(() => {
      if (!suspended && app.matches(':hover')) openIsland();
    }, 165);
  }
});
app.addEventListener('mouseleave', leaveIsland);
document.addEventListener('keydown', (e) => {
  if (modal.open || e.isComposing) return;
  if (e.target.id === 'calendar-address' && e.key === 'Enter') {
    e.preventDefault();
    app.querySelector('[data-a="calendar"][data-v="connect"]')?.click();
    return;
  }
  const typing = e.target.matches('input,textarea,select');
  if (ui.recordKey) {
    e.preventDefault();
    const key = ui.recordKey;
    if (e.key === 'Escape') {
      ui.recordKey = '';
      render();
      return;
    }
    if (['Control', 'Alt', 'Shift'].includes(e.key)) return;
    if ((!e.ctrlKey && !e.altKey) || !/^([a-z0-9]| )$/i.test(e.key)) {
      notice('Use Ctrl or Alt with a letter, digit or Space.', true);
      return;
    }
    const shortcut = [
      e.ctrlKey ? 'Ctrl' : '',
      e.altKey ? 'Alt' : '',
      e.shiftKey ? 'Shift' : '',
      e.key === ' ' ? 'Space' : e.key.toUpperCase(),
    ]
      .filter(Boolean)
      .join('+');
    if (Object.keys(P).some((id) => id.endsWith('Shortcut') && id !== key && P[id] === shortcut)) {
      notice('This shortcut is already in use.', true);
      return;
    }
    ui.recordKey = '';
    patch({ [key]: shortcut });
    return;
  }
  if (e.key === 'Escape') {
    e.preventDefault();
    if (S.kind === 'island') collapseIsland();
    else if (S.kind === 'settings' && ui.settingsQuery) {
      ui.settingsQuery = '';
      document.activeElement.blur();
      render();
    } else if (S.kind === 'panel' && ui.detail) clickAction('back', '');
    else send('hide');
    return;
  }
  if (e.ctrlKey && e.key === ',') {
    e.preventDefault();
    openSettings('general');
    return;
  }
  if (S.kind === 'command') {
    const results = app.querySelectorAll('[data-result]');
    if (!results.length) return;
    if (ui.page === 'radialMenu') {
      if (/^[1-8]$/.test(e.key)) {
        e.preventDefault();
        results[Number(e.key) - 1]?.click();
        return;
      }
      if (e.key === 'Enter' && !e.target.closest('button')) {
        e.preventDefault();
        results[ui.searchIndex]?.click();
        return;
      }
      const step = { ArrowUp: -1, ArrowDown: 1, ArrowLeft: -1, ArrowRight: 1 }[e.key];
      if (step) {
        e.preventDefault();
        ui.searchIndex = (results.length + ui.searchIndex + step) % results.length;
        render();
        results[ui.searchIndex].focus({ preventScroll: true });
      }
      return;
    }
    if (e.key === 'Enter' && e.target.matches('input')) {
      e.preventDefault();
      results[ui.searchIndex]?.click();
      return;
    }
    const columns = ui.page === 'quickLauncher' ? 3 : 1;
    const step = {
      ArrowUp: -columns,
      ArrowDown: columns,
      ArrowLeft: columns > 1 ? -1 : 0,
      ArrowRight: columns > 1 ? 1 : 0,
    }[e.key];
    if (step) {
      e.preventDefault();
      ui.searchIndex = (results.length + ((ui.searchIndex + step) % results.length)) % results.length;
      render();
      app.querySelector('.choice.selected')?.scrollIntoView({ block: 'nearest' });
    }
    return;
  }
  if (S.kind === 'reader') {
    if (e.key === ' ' || e.code === 'Space') {
      e.preventDefault();
      if (!e.repeat) readPlay();
      return;
    }
    if (typing) return;
    if (e.key === 'Home') {
      e.preventDefault();
      readSeek(0);
    }
    if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
      e.preventDefault();
      readSeek(R.index + (e.key === 'ArrowLeft' ? -1 : 1) * (e.shiftKey ? 10 : 1));
    }
    if (e.key.toLowerCase() === 'm') patch({ mirror: !P.mirror });
    return;
  }
  if (S.kind === 'panel') {
    const tabs = visibleTabs();
    if (e.ctrlKey && tabs[Number(e.key) - 1]) {
      e.preventDefault();
      tab(tabs[Number(e.key) - 1]);
      return;
    }
    if (!typing && !ui.detail && tabs.length && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
      e.preventDefault();
      tab(tabs[(tabs.indexOf(ui.tab) + (e.key === 'ArrowLeft' ? -1 : 1) + tabs.length) % tabs.length]);
    }
  }
});
window.addEventListener('resize', () => {
  if (S.kind === 'island' && ui.islandOpen && !suspended) schedulePaint();
  measure();
  drawReader(true);
});
window.addEventListener('error', (e) => send('uiError', { text: (e.message || 'Error') + ' at ' + e.lineno }));
window.addEventListener('unhandledrejection', (e) =>
  send('uiError', { text: String(e.reason?.message || 'Unexpected promise rejection') })
);
bridge?.addEventListener('message', (e) => receive(e.data));
send('ready');

function focusRadialChoice(event) {
  const target = event.target.closest?.('.radial-choice');
  if (!target || ui.page !== 'radialMenu' || S.kind !== 'command') return;
  const index = Number(target.dataset.result);
  if (ui.searchIndex !== index) {
    ui.searchIndex = index;
    render();
  }
}
app.addEventListener('pointerover', focusRadialChoice);
app.addEventListener('focusin', focusRadialChoice);
