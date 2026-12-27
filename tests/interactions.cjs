// Run the embedded app against an in-memory host. No system APIs or personal
// files are touched. This deliberately exercises controls through DOM events.
const { chromium, assert, html, fixture, P, path, out } = require('./fixtures.cjs');
(async () => {
  const browser = await chromium.launch({
    channel: 'msedge',
    headless: true,
    args: ['--no-first-run', '--disable-background-networking'],
  });
  const errors = [];
  try {
    const ctx = await browser.newContext({
      offline: true,
      viewport: { width: 900, height: 700 },
      deviceScaleFactor: 1,
    });
    const page = await ctx.newPage();
    page.setDefaultTimeout(3400);
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => {
      if (m.type() === 'error') errors.push(m.text());
    });
    await page.setContent(
      html.replace(
        '<script>',
        `<script>
      window.packets=[];
      const host={postMessageWithAdditionalObjects(m,files){packets.push({...m,count:files.length})},postMessage(m){packets.push(structuredClone(m))},addEventListener(name,fn){window.hostMessage=data=>fn({data:structuredClone(data)})}};
      Object.defineProperty(window.chrome,'webview',{value:host});
    </script><script>`
      )
    );
    const msg = async (data) => page.evaluate((m) => hostMessage(m), data);
    async function init(kind, route, w, h, options = {}, extra = {}) {
      await page.setViewportSize({ width: w, height: h });
      await page.evaluate(() => {
        prevRoute = '';
        ui.detail = '';
        ui.query = '';
        ui.sub = '';
        ui.settingsQuery = '';
        ui.temp = {};
        ui.expanded.clear();
        ui.note = 0;
        ui.islandOpen = false;
        ui.island = 'music';
        packets.length = 0;
      });
      const { prefs, kind: ignored, lib, ...data } = fixture;
      await msg({
        type: 'init',
        kind,
        page: route,
        prefs: { ...prefs, ...options },
        lib,
        data: { ...data, ...extra },
      });
      await page.waitForFunction(() => packets.some((m) => m.type === 'painted'), null, { timeout: 3000 });
    }
    const act = (a, v) => page.locator(`[data-a="${a}"]${v === undefined ? '' : `[data-v="${v}"]`}`).first();
    const click = async (a, v) => act(a, v).click();
    const value = (key) => page.locator(`[data-k="${key}"]`);
    const last = async (type) => page.evaluate((t) => packets.filter((x) => x.type === t).at(-1), type);
    const state = async (key) => page.evaluate((k) => P[k], key);
    const ui = async (key) => page.evaluate((k) => ui[k], key);
    const all = await page.evaluate(() => defs.map((f) => f.id));
    assert.equal((await last('ready')).type, 'ready');
    await init('settings', 'about', 875, 690);
    assert.equal(await page.getByText('Windows · v1.0', { exact: true }).count(), 1);
    await init('settings', 'features', 875, 690);
    await click('install', 'scrollSpeed');
    assert.ok((await state('installed')).includes('scrollSpeed'));
    await click('install', 'scrollSpeed');
    assert.ok(!(await state('installed')).includes('scrollSpeed'));
    await click('install', 'clipboardHistory');
    assert.ok((await state('disabled')).includes('clipboardHistory'));
    await click('segment', 'hub:permissions');
    await click('enable', 'clipboardHistory');
    assert.ok(await page.locator('dialog').isVisible());
    await click('cancel');
    assert.ok((await state('disabled')).includes('clipboardHistory'));
    await click('enable', 'clipboardHistory');
    await click('confirm');
    assert.ok(!(await state('disabled')).includes('clipboardHistory'));
    await click('page', 'features');
    await click('bundle', '2');
    await click('confirm');
    assert.equal((await state('installed')).length, 4);
    await click('bulk', 'none');
    await click('confirm');
    assert.equal((await state('installed')).length, 0);
    await click('bulk', 'all');
    await click('confirm');
    assert.equal((await state('installed')).length, all.length);
    await msg({ type: 'data', key: 'encoder', value: { installed: false, bytes: 38893844 } });
    await click('page', 'downloads');
    await click('encoder', 'download');
    await click('confirm');
    assert.equal((await last('encoder')).action, 'download');
    assert.ok((await state('disabled')).includes('notchAgents'));
    await click('page', 'layout');
    const initial = await state('order');
    await click('applyStyle', 'labeled');
    assert.equal(await state('width'), 392);
    await value('layoutName').fill('Work');
    await click('saveLayout');
    assert.deepEqual(await last('layoutProfile'), { type: 'layoutProfile', action: 'save', id: 'Work' });
    await click('applyStyle', 'classic');
    assert.equal(await state('width'), 332);
    await click('reorder', 'order:0:1');
    assert.equal((await state('order'))[1], initial[0]);
    await click('section', 'network');
    assert.ok((await state('hidden')).includes('network'));
    await click('toggle', 'tabLabels');
    await click('toggle', 'bottomTabs');
    await value('pref:maxHeight').selectOption('560');
    assert.equal(await state('maxHeight'), 560);
    await value('pref:anchor').selectOption('topLeft');
    assert.equal(await state('anchor'), 'topLeft');
    await value('pref:startupTab').selectOption('mixer');
    assert.equal(await state('startupTab'), 'mixer');
    assert.equal(await page.locator('.tabs.labeled').count(), 1);
    await click('resetLayout');
    assert.equal(await state('anchor'), 'tray');
    assert.equal(await state('tabLabels'), false);
    await click('page', 'general');
    await click('segment', 'theme:light');
    assert.ok(await page.locator('html.light').count());
    await click('accent', '#ae5cfa');
    assert.equal(await state('accent'), '#ae5cfa');
    assert.equal(await state('compact'), true);
    await click('toggle', 'compact');
    assert.equal(await state('compact'), false);
    await value('pref:trayIcon').selectOption('memory');
    assert.equal(await state('trayIcon'), 'memory');
    await click('page', 'sound');
    await click('openSpotifyWeb');
    assert.deepEqual(await last('launch'), { type: 'launch', id: 'spotifyWeb', action: 'connect' });
    assert.equal(await state('mediaSource'), 'auto');
    await msg({ type: 'prefs', prefs: { ...(await page.evaluate(() => P)), mediaSource: 'current' } });
    assert.equal(await state('mediaSource'), 'current');
    await value('pref:mediaSource').selectOption(fixture.media.sources[0].id);
    assert.equal(await state('mediaSource'), fixture.media.sources[0].id);
    await click('page', 'keys');
    await click('record', 'trayShortcut');
    await page.keyboard.press('Control+Shift+E');
    assert.equal(await state('trayShortcut'), 'Ctrl+Shift+E');
    await value('settingsQuery').fill('Spotify');
    assert.ok(await page.getByText('Search results', { exact: true }).count());
    await page.keyboard.press('Escape');
    assert.equal(await value('settingsQuery').inputValue(), '');
    await click('page', 'agents');
    await click('enable', 'notchAgents');
    await click('confirm');
    // Production receives its counters from a background scan after consent.
    assert.equal(await page.evaluate(() => S.usage.length), 0);
    await msg({ type: 'data', key: 'usage', value: fixture.usage });
    assert.match(await page.locator('.usage').innerText(), /112\.3K/i);
    await click('segment', 'usagePeriod:month');
    assert.equal(await page.locator('.week-bars>div').count(), 30);
    await click('segment', 'usagePeriod:day');
    assert.equal(await page.locator('.week-bars>div').count(), 24);
    await click('segment', 'usagePeriod:week');
    assert.equal(await page.locator('.week-bars>div').count(), 7);
    await click('sourceFile', 'Codex');
    assert.deepEqual(await last('sourceFile'), { type: 'sourceFile', id: 'Codex', action: 'choose' });
    assert.equal(await state('showProjects'), false);
    await click('toggle', 'showProjects');
    assert.equal(await state('showProjects'), true);
    const second = { ...fixture.usage[0], model: 'Model B', provider: 'Claude', models: { 'Model B': 400000 } };
    await msg({ type: 'data', key: 'usage', value: [...fixture.usage, second] });
    assert.equal(await page.locator('.provider-pref .provider-mark').count(), 5);
    await click('chooseSource');
    assert.ok((await page.locator('dialog .pick-source .provider-mark').count()) >= 3);
    await page.keyboard.press('Home');
    await page.keyboard.press('Enter');
    assert.match(await page.locator('.usage').innerText(), /1\.4(1)?M/i);
    await click('source', 'Claude');
    assert.equal(await page.locator('.source-trigger b').innerText(), 'Claude');
    await click('provider', 'Cursor');
    assert.ok(!(await state('providers')).includes('Cursor'));
    console.log(
      'Settings, install, consent, bundles, shortcuts, localized appearance and model panels passed.'
    );
    const opts = { installed: all, disabled: [], showIntro: false };
    await init('panel', '', 316, 380, { ...opts, installed: [], textScale: 130 });
    await page.getByRole('button', { name: 'Edit layout', exact: true }).click();
    assert.deepEqual(await last('show'), { type: 'show', kind: 'settings', page: 'layout' });
    await init('panel', 'system', 316, 396, { ...opts, installed: ['alerts'], textScale: 130 });
    assert.equal(await act('addRequirement').count(), 0);
    await init('settings', 'features', 600, 520, { ...opts, installed: ['alerts'] });
    await click('featureInfo', 'alerts');
    await click('addRequirement', 'alerts:monitorMemory');
    assert.deepEqual(await state('installed'), ['alerts', 'monitorMemory']);
    assert.equal(await act('addRequirement', 'alerts:monitorCPU').count(), 0);
    await init('settings', 'features', 612, 510, {
      ...opts,
      installed: ['notchLiveEqualizer', 'music'],
      disabled: ['music'],
      islandSections: [],
    });
    await click('featureInfo', 'notchLiveEqualizer');
    await click('addRequirement', 'notchLiveEqualizer:notch');
    await click('featureInfo', 'notchLiveEqualizer');
    await click('addRequirement', 'notchLiveEqualizer:music');
    assert.deepEqual(await state('installed'), ['notchLiveEqualizer', 'music', 'notch']);
    assert.deepEqual(await state('islandSections'), ['music']);
    assert.deepEqual(await state('disabled'), []);
    assert.equal(await act('addRequirement').count(), 0);
    await init('settings', 'features', 591, 456, { ...opts, installed: ['notchGestures'] });
    await click('featureInfo', 'notchGestures');
    await click('addRequirement', 'notchGestures:notch');
    assert.deepEqual(await state('installed'), ['notchGestures', 'notch']);
    assert.equal(await page.locator('dialog').isVisible(), false);
    console.log('Empty panel recovery and optional dependency choices passed.');
    await init('settings', 'sound', 745, 532, { ...opts, disabled: ['audioPriority'] });
    await click('enable', 'audioPriority');
    await click('confirm');
    await value('rankDevice:outputPriority').selectOption('d1');
    await value('rankDevice:outputPriority').selectOption('d2');
    await value('rankDevice:inputPriority').selectOption('m1');
    assert.deepEqual(await state('inputPriority'), [['m1', 'USB microphone']]);
    await click('reorder', 'outputPriority:1:-1');
    assert.equal((await state('outputPriority'))[0][0], 'd2');
    await click('unrank', 'outputPriority:1');
    assert.equal((await state('outputPriority')).length, 1);
    assert.equal(await last('priority'), undefined);
    await click('applyRanks');
    assert.deepEqual(await last('priority'), { type: 'priority' });
    await click('enable', 'audioPriority');
    assert.equal(await value('rankDevice:outputPriority').count(), 0);
    console.log('Device priority, explicit apply and permission revocation passed.');
    await init('panel', 'mixer', 332, 690, opts);
    await click('media', 'shuffle');
    assert.equal((await last('media')).value, 1);
    await click('media', 'repeat');
    assert.equal((await last('media')).value, 1);
    await click('media', 'toggle');
    assert.equal((await last('media')).action, 'toggle');
    assert.equal((await last('media')).source, fixture.media.sourceId);
    await value('seek').press('ArrowRight');
    assert.equal((await last('media')).action, 'seek');
    await click('mute', 'out');
    assert.deepEqual(await last('audio'), { type: 'audio', action: 'mute', target: 'out' });
    await click('pinMixer', 'Spotify');
    assert.ok((await state('mixerPins')).includes('Spotify'));
    await value('volume:out').press('ArrowRight');
    assert.equal((await last('audio')).value, 40);
    await msg({ type: 'data', key: 'media', value: { available: false } });
    await page.waitForFunction(() => !document.querySelector('.player'));
    assert.equal(await act('connectSpotify').count(), 0);
    assert.equal(await act('openSpotifyWeb').count(), 0);
    assert.equal(await value('pref:mediaSource').count(), 0);
    await init('settings', 'sound', 768, 665, opts, { media: { available: false } });
    await click('connectSpotify');
    assert.deepEqual(await last('launch'), { type: 'launch', id: 'spotify', action: 'connect' });
    // The Rust launcher, including browser fallback, owns the source selection.
    assert.equal(await state('mediaSource'), 'auto');
    await msg({ type: 'prefs', prefs: { ...(await page.evaluate(() => P)), mediaSource: 'spotify' } });
    assert.equal(await state('mediaSource'), 'spotify');
    await click('openSpotifyWeb');
    assert.deepEqual(await last('launch'), { type: 'launch', id: 'spotifyWeb', action: 'connect' });
    assert.equal(await state('mediaSource'), 'spotify');
    await msg({ type: 'prefs', prefs: { ...(await page.evaluate(() => P)), mediaSource: 'current' } });
    assert.equal(await value('pref:mediaSource').inputValue(), 'current');
    await value('pref:mediaSource').selectOption('spotify');
    await value('pref:mediaSource').selectOption('current');
    assert.equal(await state('mediaSource'), 'current');
    await init('panel', 'mixer', 332, 680, opts);
    await click('toggle', 'pinned');
    assert.equal(await state('pinned'), true);
    await page.keyboard.press('Control+3');
    assert.equal(await ui('tab'), 'system');
    await click('expand', 'cpu');
    await click('tab', 'utilities');
    await click('tool', 'switcher');
    assert.equal(await state('livePreviews'), false);
    await msg({
      type: 'data',
      key: 'windows',
      value: [
        ...fixture.windows,
        { id: 'second', display: 2, title: 'Design review', app: 'Editor' },
        { id: 'sleeping', display: 2, title: 'Hidden app', app: 'Sample', minimized: true },
      ],
    });
    await act('window', 'activate:second').hover();
    await page.waitForTimeout(255);
    assert.equal(await last('windowPreview'), undefined);
    await click('toggle', 'livePreviews');
    await act('window', 'activate:second').hover();
    await page.waitForFunction(
      () => packets.some((p) => p.type === 'windowPreview' && p.id === 'second'),
      null,
      { timeout: 2400 }
    );
    await value('windowDisplay').selectOption('1');
    assert.equal((await last('windowPreview')).id, '');
    assert.equal(await act('window', 'activate:second').count(), 0);
    assert.equal(await act('window', 'activate:a123').count(), 1);
    await value('windowDisplay').selectOption('2');
    assert.equal(await act('window', 'activate:second').count(), 1);
    assert.equal(await page.locator('[data-window-preview="sleeping"]').count(), 0);
    await page.mouse.move(2, 2);
    await value('windowDisplay').focus();
    await page.keyboard.press('Tab');
    await page.keyboard.press('Tab');
    await page.waitForFunction(
      () => packets.filter((p) => p.type === 'windowPreview').at(-1)?.id === 'second',
      null,
      { timeout: 2400 }
    );
    await click('back');
    assert.equal((await last('windowPreview')).id, '');
    await msg({ type: 'data', key: 'windows', value: fixture.windows });
    await click('tool', 'windowLayout');
    await click('window', 'six1:a123');
    assert.deepEqual(await last('window'), { type: 'window', action: 'six1', id: 'a123' });
    await click('back');
    await click('tool', 'quitApps');
    await click('window', 'close:a123');
    await click('cancel');
    assert.equal((await last('window')).action, 'six1');
    await click('back');
    await click('tool', 'scratchpad');
    await click('newNote');
    await value('noteTitle').fill('A new title');
    await value('noteText').fill('## Test\n\n**bold** <script>window.injected=1</script>');
    assert.equal((await last('library')).value.at(-1).title, 'A new title');
    await click('preview');
    assert.equal(await page.locator('article h2').innerText(), 'Test');
    assert.equal(await page.evaluate(() => window.injected), undefined);
    await click('back');
    await click('tool', 'textSnippets');
    await click('editSnippet', '-1');
    await value('trigger').fill('today');
    await value('snippetText').fill('Current year ');
    await click('placeholder', 'year');
    await click('saveSnippet');
    await click('insertSnippet', '0');
    assert.equal((await last('copy')).text, 'Current year ' + new Date().getFullYear());
    await click('back');
    await click('tool', 'urlCleaner');
    await value('url').fill('https://example.com/z?a=x%20y&utm_medium=mail&b=3#top');
    await click('copy');
    assert.equal((await last('copy')).text, 'https://example.com/z?a=x%20y&b=3#top');
    await click('back');
    await click('tool', 'teleprompter');
    await value('script').fill('One, two, three.');
    await click('segment', 'mode:words');
    await click('speech', 'download');
    assert.equal((await last('speech')).action, 'download');
    await msg({ type: 'data', key: 'speech', value: { downloading: true, received: 1024, bytes: 2048 } });
    await click('speech', 'cancel');
    assert.equal((await last('speech')).action, 'cancel');
    await msg({ type: 'data', key: 'speech', value: { installed: true } });
    await click('reader', 'words');
    assert.equal((await last('show')).page, 'words');
    console.log('Media routing, windows, notes, snippets, URL cleanup and model download controls passed.');
    await init('panel', 'shelf', 332, 610, opts);
    await page.evaluate(() => {
      const data = new DataTransfer();
      data.items.add(new File(['example'], 'one.txt'));
      data.items.add(new File(['second'], 'two.txt'));
      app.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: data }));
    });
    assert.deepEqual(await last('shelfFiles'), { type: 'shelfFiles', count: 2 });
    await msg({
      type: 'data',
      key: 'shelf',
      value: [
        { label: 'one.txt', file: true },
        { label: 'two.txt', file: true },
      ],
    });
    await click('shelf', 'files');
    assert.equal((await last('shelf')).action, 'files');
    await page.evaluate(() => {
      const data = new DataTransfer();
      data.setData('text/plain', 'Shelf sample');
      app.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer: data }));
    });
    assert.equal((await last('shelf')).text, 'Shelf sample');
    await init('panel', 'uninstaller', 332, 545, opts, {
      programs: [
        { name: 'Notes', size: 128, publisher: 'Alpha' },
        { name: 'Reader', size: 4024, publisher: 'Beta' },
      ],
    });
    await click('appSort', 'size');
    await click('copyResult');
    assert.equal((await last('copy')).text, 'Reader');
    await value('query').fill('Alpha');
    await click('copyResult');
    assert.equal((await last('copy')).text, 'Notes');
    await init('panel', 'videoTools', 332, 650, opts);
    await value('video:format').selectOption('gif');
    await value('video:seconds').fill('200');
    await value('video:seconds').press('Tab');
    await click('convertVideo', 'start');
    assert.equal((await last('video')).seconds, 60);
    assert.ok((await last('video')).width <= 854);
    await msg({ type: 'data', key: 'video', value: { busy: true, elapsed: 1, size: 521 } });
    await click('convertVideo', 'cancel');
    assert.equal((await last('video')).action, 'cancel');
    await init(
      'settings',
      'downloads',
      845,
      700,
      { ...opts, disabled: ['teleprompter'] },
      { speech: { installed: true } }
    );
    await click('speech', 'remove');
    await click('confirm');
    assert.equal((await last('speech')).action, 'remove');
    await init('island', '', 238, 35, opts);
    await msg({ type: 'level', value: 83 });
    await msg({ type: 'level', value: 0 });
    assert.equal(await page.evaluate(() => Math.max(...levels)), 0);
    await page.evaluate(() => app.dispatchEvent(new WheelEvent('wheel', { deltaX: 64 })));
    assert.equal((await last('media')).action, 'next');
    assert.equal((await last('media')).source, fixture.media.sourceId);
    await click('openIsland');
    await page.waitForFunction(() => packets.some((p) => p.type === 'size' && p.h > 150 && p.expanded));
    await page.setViewportSize({ width: 390, height: 240 });
    await click('islandTab', 'notchAgents');
    await page.waitForFunction(() => packets.some((p) => p.type === 'size' && p.h > 360));
    await click('moreIsland');
    await page.locator('dialog [data-a="islandTab"][data-v="notchTimer"]').click();
    await click('timer', 'start');
    assert.equal((await last('timer')).action, 'start');
    await click('collapseIsland');
    assert.equal(await ui('islandOpen'), false);
    await init('command', 'radialMenu', 356, 356, opts);
    assert.equal(await page.locator('.radial-choice').count(), 6);
    await page.keyboard.press('ArrowRight');
    assert.equal(await ui('searchIndex'), 1);
    await page.keyboard.press('Enter');
    assert.equal((await last('show')).page, 'windowLayout');
    await page.keyboard.press('3');
    assert.equal((await last('show')).page, 'notchTimer');
    await init('command', 'commandBar', 548, 415, opts);
    for (const [q, result] of [
      ['7 * (3 + 2)', '35'],
      ['2^3^2', '512'],
      ['12 ft to in', '144 in'],
      ['32 F to C', '0 c'],
      ['2 MiB to KiB', '2048 kib'],
    ]) {
      await value('query').fill(q);
      await page.keyboard.press('Enter');
      assert.equal((await last('copy')).text, result);
    }
    await value('query').fill('');
    await page.keyboard.press('ArrowDown');
    assert.equal(await ui('searchIndex'), 1);
    await page.keyboard.press('Enter');
    assert.equal((await last('show')).page, 'windowLayout');
    await init('reader', 'words', 710, 305, opts);
    await click('readPlay');
    assert.equal(await last('voice'), undefined);
    await click('confirm');
    assert.equal((await last('voice')).action, 'words');
    await msg({ type: 'voice', value: { speaking: true, words: 'testing the reader', final: false } });
    assert.equal(await page.evaluate(() => R.index), 3);
    await msg({ type: 'hidden' });
    assert.equal((await last('voice')).action, 'stop');
    await msg({ type: 'show', page: 'manual' });
    await page.keyboard.press('ArrowRight');
    assert.equal(await page.evaluate(() => R.index), 1);
    await page.keyboard.press('Space');
    await page.waitForFunction(() => R.index > 1);
    await page.keyboard.press('Space');
    assert.equal(await page.evaluate(() => R.run), false);
    console.log('Island expansion, command bar arithmetic and reader consent, tracking and pause passed.');
    assert.deepEqual(errors, []);
  } finally {
    if (errors.length) console.error(errors.slice(0, 8));
    await browser.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
