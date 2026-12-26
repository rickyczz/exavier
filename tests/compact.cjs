// SPDX-License-Identifier: GPL-3.0-or-later
// Active Windows-like webview messaging, using synthetic data only.
const { chromium, assert, fixture, html, out, path } = require('./fixtures.cjs');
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
      viewport: { width: 316, height: 680 },
      deviceScaleFactor: 1.5,
      reducedMotion: 'reduce',
    });
    const page = await ctx.newPage();
    page.setDefaultTimeout(5000);
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('request', (req) => {
      if (/^https?:/.test(req.url())) errors.push('Unexpected request');
    });
    await page.setContent(
      html.replace(
        '<script>',
        `<script>
 window.packets=[];
 Object.defineProperty(window.chrome,'webview',{value:{
 postMessage(m){packets.push(structuredClone(m))},
 addEventListener(_,fn){window.hostMessage=data=>fn({data:structuredClone(data)})}
 }});
 </script><script>`
      )
    );
    const setup = async (kind, pageName, w, h, prefs = {}, extra = {}) => {
      await page.setViewportSize({ width: w, height: h });
      await page.evaluate(
        ([fixture, kind, pageName, prefs, extra]) => {
          const { prefs: base, lib, kind: k, ...data } = fixture;
          if (P.installed) hostMessage({ type: 'hidden' });
          ui.temp = {};
          ui.sub = '';
          ui.detail = '';
          ui.island = 'music';
          ui.dayOffset = 0;
          prevRoute = '';
          packets.length = 0;
          hostMessage({
            type: 'init',
            page: pageName,
            kind,
            prefs: { ...base, ...prefs },
            lib,
            data: { ...data, ...extra },
          });
        },
        [fixture, kind, pageName, prefs, extra]
      );
      await frame();
    };
    const packet = (type) => page.evaluate((t) => packets.filter((m) => m.type === t).at(-1), type);
    const frame = () =>
      page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r()))));
    const host = async (m) => {
      await page.evaluate((m) => hostMessage(m), m);
      await frame();
    };
    const data = (key, value) => host({ type: 'data', key, value });
    const ctl = (a, v) => page.locator(`[data-a="${a}"]${v == null ? '' : '[data-v="' + v + '"]'}`).first();
    const field = (key) => page.locator(`[data-k="${key}"]`);
    const pref = (key) => page.evaluate((k) => P[k], key);
    const click = async (a, v) => {
      await ctl(a, v).click();
      await frame();
    };
    const snap = async (name, resize = false) => {
      if (resize) {
        await frame();
        const size = await packet('size');
        if (size) await page.setViewportSize({ width: size.w, height: Math.ceil(size.h) });
      }
      await frame();
      if (['width', 'expanded'].includes(name)) {
        const room = await page.evaluate(() => {
          const s = document.querySelector('.island-scroll');
          return s.scrollHeight - s.clientHeight;
        });
        assert.ok(room <= 1, 'Unexpectedly clipped ' + name + ' card by ' + room + ' pixels.');
      }
      await page.screenshot({ animations: 'disabled', path: path.join(out, 'compact-' + name + '.png') });
    };
    const simulatedCover = await page.evaluate(() => {
      // A tiny original illustration for the synthetic album and app fixtures.
      const c = document.createElement('canvas');
      c.width = c.height = 200;
      const g = c.getContext('2d');
      const grad = g.createLinearGradient(15, 0, 35, 200);
      grad.addColorStop(0, '#405181');
      grad.addColorStop(0.53, '#f9ac85');
      grad.addColorStop(0.85, '#56304d');
      g.fillStyle = grad;
      g.fillRect(0, 0, 200, 200);
      g.fillStyle = '#ffedc6';
      g.beginPath();
      g.arc(126, 94, 28, 0, Math.PI * 2);
      g.fill();
      for (const [color, y, offset] of [
        ['#7e4c6c', 108, 5],
        ['#54344f', 127, 17],
        ['#272a43', 150, 43],
        ['#161d34', 170, 8],
      ]) {
        g.fillStyle = color;
        g.beginPath();
        g.moveTo(0, 200);
        for (let x = 0; x <= 200; x += 4)
          g.lineTo(x, y + Math.sin((x + offset) / 25) * 14 + Math.cos((x + offset) / 13) * 5);
        g.lineTo(200, 200);
        g.fill();
      }
      return c.toDataURL('image/png');
    });
    const media = { ...fixture.media, artist: 'Northern Lines', art: simulatedCover };
    const additions = (...ids) => [...new Set([...fixture.prefs.installed, ...ids])];
    // Even a legacy payload with adapter details must render traffic only.
    const traffic = {
      stats: {
        ...fixture.stats,
        network: { ...fixture.stats.network, adapters: [['Example adapter', '192.0.2.15']] },
      },
      history: fixture.history,
    };
    for (const [kind, view, width] of [
      ['panel', 'network', 316],
      ['panel', 'monitorNetwork', 316],
      ['island', 'monitorNetwork', 390],
    ]) {
      await setup(kind, view, width, 680, { theme: 'dark' }, traffic);
      const body = await page.locator('body').innerText();
      for (const label of ['Download', 'Upload', 'This session', 'Received', 'Sent', 'Network settings']) {
        assert.ok(body.includes(label), kind + ' missing ' + label);
      }
      assert.doesNotMatch(body, /local addresses|adapter|192\.0\.2\.15/i);
      assert.equal(await page.locator('[data-a="copy"]').count(), 0);
      assert.equal(await page.locator('.chart').count(), 2);
      if (view === 'network') await snap('network', true);
      await click('netReset');
      assert.ok(await packet('netReset'));
      await click('launch', 'network');
      assert.equal((await packet('launch')).id, 'network');
    }
    await setup('panel', 'mixer', 316, 680, {}, { media: { available: false } });
    assert.equal(await pref('compact'), true);
    assert.equal(await pref('width'), 316);
    assert.deepEqual(await page.evaluate(() => visibleTabs()), ['keepAwake', 'mixer', 'system', 'network']);
    assert.equal(
      await page.locator('[data-a="connectSpotify"],[data-a="openSpotifyWeb"],.player,.callout').count(),
      0
    );
    assert.equal(await page.locator('.app-mute').count(), 3);
    assert.equal(await field('volume:mic').count(), 0);
    assert.equal(await field('volume:out').count(), 1);
    await click('foldSound', 'devices');
    assert.equal(await field('volume:mic').count(), 1);
    await click('foldSound', 'devices');
    await data('media', media);
    assert.equal(await page.locator('.cover img').getAttribute('src'), simulatedCover);
    for (const action of ['previous', 'toggle', 'next']) {
      await click('media', action);
      assert.equal((await packet('media')).action, action);
    }
    await click('mute', 'a1');
    assert.equal((await packet('audio')).target, 'a1');
    await snap('sound', true);
    await click('foldSound', 'apps');
    assert.equal(await page.locator('.mixer-row').count(), 0);
    await click('foldSound', 'player');
    assert.equal(await field('seek').count(), 0);
    assert.ok((await pref('soundFolded')).includes('player'));
    for (const style of ['compact', 'detailed', 'icons']) {
      await setup(
        'panel',
        'mixer',
        316,
        690,
        { mixerStyle: style, textScale: 130 },
        {
          media,
          audio: {
            ...fixture.audio,
            apps: fixture.audio.apps.map((d, i) =>
              i === 0 ? { ...d, icon: simulatedCover, canRoute: true } : d
            ),
          },
        }
      );
      assert.equal(await page.locator('.app-mute .native-icon img').count(), 1);
      assert.equal(await field('volume:a1').count(), 1);
      assert.equal(await field('route:a0').count(), style === 'detailed' ? 1 : 0);
      assert.equal(await page.locator('.mixer-row strong').count(), style === 'icons' ? 0 : 3);
      assert.equal(
        await page.evaluate(() =>
          [...document.querySelectorAll('.mixer-row,.level,.sound-block')].some(
            (el) => el.scrollWidth > el.clientWidth + 1
          )
        ),
        false
      );
    }
    await setup('settings', 'general', 900, 710);
    await click('segment', 'theme:solid');
    assert.equal(await pref('panelColor'), '#000000');
    for (const color of ['#ffffff', '#1546a0', '#b32235', '#000000']) {
      await click('paint', 'panelColor:' + color);
      const contrast = await page.evaluate(() => {
        const foreground = solidInk(P.panelColor);
        const a = luminance(foreground),
          b = luminance(P.panelColor);
        const current = getComputedStyle(document.body);
        return [current.backgroundColor, current.color, (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)];
      });
      assert.equal(
        contrast[0],
        'rgb(' +
          color
            .slice(1)
            .match(/../g)
            .map((c) => parseInt(c, 16))
            .join(', ') +
          ')'
      );
      assert.ok(contrast[2] > 4.5);
      assert.equal(contrast[1], color === '#ffffff' ? 'rgb(0, 0, 0)' : 'rgb(255, 255, 255)');
    }
    await field('pref:islandColor').fill('#5e2341');
    assert.equal(await pref('islandColor'), '#5e2341');
    await click('paint', 'panelColor:#ffffff');
    await click('paint', 'islandColor:#1546a0');
    await snap('colors');
    await click('segment', 'theme:dark');
    assert.equal(await pref('panelColor'), '');
    assert.equal(await pref('islandColor'), '#1546a0');
    await click('page', 'island');
    await click('dockIsland', 'right');
    assert.equal(await pref('islandDock'), 'right');
    await click('toggle', 'islandLocked');
    assert.equal(await pref('islandLocked'), true);
    await field('pref:islandGlance').selectOption('network');
    assert.equal(await pref('islandGlance'), 'network');
    const slider = field('pref:islandWidth');
    await slider.scrollIntoViewIfNeeded();
    const box = await slider.boundingBox();
    await page.mouse.move(box.x + box.width * 0.3, box.y + box.height / 2);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width - 1, box.y + box.height / 2, { steps: 7 });
    await frame();
    assert.equal((await packet('islandPreview')).width, 640);
    assert.equal((await packet('islandPreview')).commit, undefined);
    assert.equal(await pref('islandWidth'), 390);
    assert.equal(await page.locator('[data-width]').textContent(), '640 px');
    await page.mouse.up();
    await frame();
    assert.equal((await packet('islandPreview')).commit, true);
    assert.equal(await pref('islandWidth'), 640);
    await snap('placement');
    console.log(
      'Compact tabs, live media, three mixers, folding, solid colors, saved positions and continuous width preview passed.'
    );

    await setup('island', '', 174, 35, { islandColor: '#ffffff' }, { media: { available: false } });
    assert.equal((await packet('size')).w, 174);
    assert.equal(await page.locator('.island-grip').count(), 1);
    await click('showPanel');
    assert.equal((await packet('show')).kind, 'panel');
    await host({ type: 'islandPreview', width: 332 });
    assert.equal((await packet('size')).w, 332);
    await page.setViewportSize({ width: 332, height: 255 });
    await host({ type: 'islandPreview', width: 640 });
    assert.equal((await packet('size')).w, 640);
    assert.equal((await packet('size')).expanded, true);
    assert.equal(await page.locator('.width-guide').innerText(), '640 px');
    await page.setViewportSize({ width: 640, height: 280 });
    await snap('width', true);
    await host({ type: 'islandPreview', width: null });
    assert.equal((await packet('size')).expanded, false);
    assert.equal((await packet('size')).w, 174);
    await setup('island', '', 278, 35, { islandLocked: true, islandColor: '#1546a0' }, { media });
    assert.equal(await page.locator('.island-grip').count(), 0);
    assert.equal(await page.locator('.cover img').count(), 1);
    await snap('playing', true);
    await click('openIsland');
    assert.equal((await packet('size')).expanded, true);
    await snap('expanded', true);
    await click('pinIsland');
    await host({ type: 'islandPreview', width: 640 });
    await host({ type: 'islandPreview', width: null });
    assert.equal((await packet('size')).expanded, true);
    await click('collapseIsland');
    await page.setViewportSize({ width: 174, height: 35 });
    for (const glance of ['clock', 'network', 'system', 'volume', 'awake', 'mark']) {
      await setup(
        'island',
        '',
        180,
        35,
        { islandGlance: glance, islandActivity: false, textScale: 130 },
        { media }
      );
      const size = await packet('size');
      await page.setViewportSize({ width: size.w, height: size.h });
      await frame();
      assert.equal(await page.locator('.cover').count(), 0);
      assert.equal(
        await page.evaluate(() =>
          [...document.querySelectorAll('.small-island,.island-glance')].some(
            (e) => e.scrollWidth > e.clientWidth + 1
          )
        ),
        false,
        glance
      );
    }
    // The compact island grows in place. Both activities have their own target.
    const focus = { duration: 1500, running: true, elapsed: 163 };
    const together = {
      installed: additions('notchTimer'),
      islandHover: false,
      islandSections: ['music', 'notchTimer'],
    };
    const fitIsland = async () => {
      const size = await packet('size');
      await page.setViewportSize({ width: size.w, height: size.h });
      await frame();
      return size;
    };
    await setup('island', '', 278, 35, together, { media });
    const songOnly = await fitIsland();
    await data('timers', focus);
    const withTimer = await fitIsland();
    assert.ok(withTimer.w > songOnly.w && withTimer.w <= (await pref('islandWidth')));
    assert.equal(withTimer.h, 35);
    assert.equal(await page.locator('.island-glance').count(), 2);
    assert.equal(await ctl('openIsland', 'music').locator('img').count(), 1);
    assert.match(await ctl('openIsland', 'notchTimer').innerText(), /^22:/);
    await snap('music-timer');
    await click('openIsland', 'music');
    await fitIsland();
    await snap('music-timer-open', true);
    assert.equal(await field('seek').count(), 1);
    assert.equal(await page.locator('[data-clock=timer]').count(), 1);
    await click('media', 'next');
    assert.equal((await packet('media')).source, media.sourceId);
    await click('timer', 'pause');
    assert.equal((await packet('timer')).action, 'pause');
    await data('timers', { ...focus, running: false, paused: true });
    await click('timer', 'start');
    assert.equal((await packet('timer')).action, 'start');
    await click('collapseIsland');
    await fitIsland();
    await click('openIsland', 'notchTimer');
    await fitIsland();
    assert.equal(await page.locator('.timer-main').count(), 1);
    assert.equal(await page.locator('.live-player img').count(), 1);
    await snap('timer-music-open', true);
    await click('media', 'toggle');
    assert.equal((await packet('media')).action, 'toggle');
    await data('media', { ...media, playing: false });
    assert.equal(await ctl('media', 'toggle').getAttribute('title'), 'Play music');
    await data('media', media);
    await click('collapseIsland');
    await data('timers', { running: false, paused: false });
    assert.equal((await fitIsland()).w, songOnly.w);
    await data('timers', focus);
    await data('media', { available: false });
    assert.equal((await fitIsland()).w, 200);
    assert.equal(await page.locator('.cover').count(), 0);
    for (const islandSections of [
      ['music'],
      ['notchTimer'],
      ['music', 'notchTimer', 'notchAgents'],
      ['notchTimer', 'notchAgents'],
      ['music', 'notchAgents'],
    ]) {
      await setup(
        'island',
        '',
        332,
        35,
        {
          ...together,
          islandSections,
          installed: additions('notchTimer', 'notchAgents'),
          disabled: [],
          islandWidth: 332,
          islandColor: '#ffffff',
          textScale: 130,
        },
        { media: { ...media, title: 'Long title · '.repeat(16) }, timers: { ...focus, duration: 86400 } }
      );
      await fitIsland();
      assert.equal(await page.locator('.island-glance').count(), islandSections.length);
      assert.equal(
        await page.evaluate(() =>
          [...document.querySelectorAll('.small-island,.island-glance,[data-clock=timer]')].some(
            (el) => el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1
          )
        ),
        false,
        islandSections.join('+')
      );
      if (islandSections.length === 3) {
        await snap('all-activities');
        await click('openIsland', 'music');
        await fitIsland();
        await snap('all-activities-open', true);
        assert.equal(await page.locator('.live-agent').count(), 1);
        assert.equal(await page.locator('.live-timer').count(), 1);
        assert.equal(await page.locator('.player').count(), 1);
      }
    }
    await setup('island', '', 174, 35, { ...together, islandActivity: false }, { media, timers: focus });
    assert.equal(await page.locator('[data-clock=local]').count(), 1);
    assert.equal(await page.locator('[data-clock=timer],.cover').count(), 0);
    const aiPrefs = { installed: additions('notchAgents'), disabled: [], usagePeriod: 'week', theme: 'dark' };
    await setup('panel', 'notchAgents', 316, 720, aiPrefs);
    const dollars = () => page.locator('.cost-summary strong').innerText();
    assert.equal(await dollars(), '$1.86');
    await snap('ai-cost', true);
    await click('expand', 'costDetails');
    assert.match(await page.locator('.cost-detail').innerText(), /Cache reads/);
    assert.match(await page.locator('.cost-detail').innerText(), /\$0\.8553/);
    await snap('ai-cost-detail', true);
    await page.locator('.day-link').click();
    await frame();
    assert.equal(await dollars(), '$0.13');
    assert.equal(await page.locator('.day-sessions .session-entry').count(), 3);
    assert.deepEqual(await page.locator('.day-sessions .session-usd strong').allInnerTexts(), [
      '$0.06',
      '$0.04',
      '$0.03',
    ]);
    assert.deepEqual(await page.locator('.api-history .session-usd strong').allInnerTexts(), [
      '$1.86',
      '$6.48',
    ]);
    await click('expand', 'costDetails');
    await snap('day-sessions', true);
    await page.locator('.api-history [data-v="usagePeriod:month"]').click();
    await frame();
    assert.equal(await dollars(), '$6.48');
    await click('segment', 'usagePeriod:week');
    await click('expand', 'costDetails');
    const row = fixture.usage[0];
    const other = {
      ...row,
      provider: 'Claude',
      model: 'claude-sonnet-4-6',
      models: { 'claude-sonnet-4-6': 706232 },
      records: 1,
      reportedRecords: 1,
      cost: 0,
      estimatedRecords: 0,
      estimate: {},
      running: false,
    };
    const unpriced = { ...other, provider: 'Cursor', reportedRecords: 0, cost: null };
    await data('usage', [row, other, unpriced]);
    await click('chooseSource');
    await click('source', 'All sources');
    assert.equal(await dollars(), '$1.86');
    assert.match(await page.locator('.cost-partial').innerText(), /55 of 56 records/);
    assert.match(await page.locator('.cost-detail').innerText(), /Reported by tool/);
    await click('source', 'Claude');
    assert.equal(await dollars(), '$0.00');
    assert.match(await page.locator('.cost-summary').innerText(), /Reported cost/);
    await click('chooseSource');
    await click('source', 'Cursor');
    assert.equal(await dollars(), '—');
    assert.match(await page.locator('.cost-summary').innerText(), /Cost unavailable/);
    await data('usage', [{ ...unpriced, estimatedRecords: 1, estimate: { output: 0.002 } }]);
    assert.equal(await dollars(), '<$0.01');
    await click('expand', 'costDetails');
    await data('usage', [row, { ...other, cost: 1.25 }]);
    await click('chooseSource');
    await click('source', 'All sources');
    assert.equal(await dollars(), '$3.11');
    assert.equal(await page.locator('.cost-partial').count(), 0);
    await snap('ai-combined', true);
    await click('segment', 'usagePeriod:day');
    assert.equal(await page.locator('.day-sessions .session-entry').count(), 4);
    await click('sessionCount', 'more');
    assert.equal(await page.locator('.day-sessions .session-entry').count(), 6);
    await click('sessionCount', 'fewer');
    assert.equal(await page.locator('.day-sessions .session-entry').count(), 4);
    assert.deepEqual(await page.locator('.api-history .session-usd strong').allInnerTexts(), [
      '$3.11',
      '$12.95',
    ]);
    await setup('island', 'notchAgents', 332, 640, { ...aiPrefs, textScale: 130 });
    assert.equal(await dollars(), '$1.86');
    await click('expand', 'costDetails');
    assert.ok(await page.locator('.cost-detail').isVisible());
    await click('expand', 'costDetails');
    console.log('Network totals, simultaneous activities and scoped USD costs passed.');
    const calendar = {
      provider: 'Google Calendar',
      last: Math.floor(Date.now() / 1000),
      revision: 2,
      connected: true,
      minutes: 15,
    };
    const prefs = { installed: additions('notchCalendar') };
    await setup('settings', 'calendar', 838, 740, prefs, { calendar: {} });
    await page
      .locator('#calendar-address')
      .fill('https://calendar.google.com/calendar/ical/example/private-DEMO/basic.ics');
    await click('calendar', 'connect');
    assert.equal((await packet('calendar')).action, 'connect');
    assert.equal(await page.locator('#calendar-address').inputValue(), '');
    assert.equal(await page.evaluate(() => JSON.stringify(P).includes('private-DEMO')), false);
    await data('calendar', calendar);
    await snap('calendar-settings');
    await click('calendar', 'refresh');
    assert.equal((await packet('calendar')).action, 'refresh');
    await click('calendar', 'disconnect');
    await click('confirm');
    assert.equal((await packet('calendar')).action, 'disconnect');
    await setup('panel', 'notchCalendar', 316, 620, prefs, { calendar });
    const requested = await packet('calendarMonth');
    const today = await page.evaluate(() => dateKey(new Date())),
      key = today.slice(0, 7);
    assert.equal(requested.month, Number(today.slice(5, 7)));
    const items = [
      {
        start: today,
        end: today,
        time: '09:30',
        until: '10:15',
        title: 'Design review',
        location: 'Studio 3',
      },
      {
        start: today,
        end: today,
        time: '14:00',
        until: '14:30',
        title: 'Weekly planning',
        location: 'Video call',
      },
    ];
    for (const day of ['03', '06', '10', '12', '20', '23'])
      if (today !== key + '-' + day)
        items.push({ ...items[0], start: key + '-' + day, end: key + '-' + day });
    await host({ type: 'calendarMonth', value: { key, revision: 2, items } });
    assert.equal(await page.locator('.agenda-event').count(), 2);
    await snap('calendar', true);
    await click('selectDay', key + '-03');
    assert.ok(await page.locator('.agenda-event').count());
    await click('month', '1');
    assert.notEqual((await packet('calendarMonth')).month, requested.month);
    await click('month', '0');
    await host({
      type: 'calendarMonth',
      value: {
        key,
        revision: 2,
        items: [{ ...items[0], title: '<img src=x onerror=alert(1)>', location: '<b>Test</b>' }],
      },
    });
    assert.equal(await page.locator('.agenda-event img,.agenda-event b').count(), 0);
    await data('calendar', { connected: false, revision: 3 });
    assert.equal(await page.locator('.agenda-event').count(), 0);
    await host({ type: 'calendarMonth', value: { key, revision: 2, items } });
    assert.equal(await page.locator('.agenda-event').count(), 0);
    await setup('panel', 'fileConverter', 316, 540, { installed: additions('fileConverter') });
    for (const [source, targets] of Object.entries({
      csv: ['json', 'tsv'],
      tsv: ['json', 'csv'],
      json: ['csv', 'tsv'],
      md: ['txt', 'html'],
      txt: ['html', 'rtf'],
    })) {
      await field('convertFrom').selectOption(source);
      for (const to of targets) {
        await field('convertTo').selectOption(to);
        await click('convertFile');
        assert.deepEqual(await packet('convertFile'), { type: 'convertFile', id: source, action: to });
      }
    }
    await data('conversion', { format: 'rtf', size: 1294 });
    assert.match(await page.locator('.content-inner').innerText(), /RTF saved/i);
    await snap('converter', true);
    await setup(
      'settings',
      'windows',
      768,
      640,
      { installed: additions('scrollSpeed') },
      { device: { lines: 3 } }
    );
    await field('scrollLines').selectOption('6');
    assert.deepEqual(await packet('mouse'), { type: 'mouse', action: 'lines', value: 6 });
    console.log(
      'All compact readouts, calendar privacy, event switching, file conversion and in-settings scroll speed passed.'
    );
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
