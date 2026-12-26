const { chromium, fs, path, assert, out, P, html, fixture } = require('./fixtures.cjs');
(async () => {
  const browser = await chromium.launch({
    channel: 'msedge',
    headless: true,
    args: ['--no-first-run', '--disable-background-networking'],
  });
  try {
    const context = await browser.newContext({
      viewport: { width: 332, height: 650 },
      deviceScaleFactor: Number(process.env.DPR || 1.5),
      offline: true,
    });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => {
      if (m.type() === 'error') errors.push(m.text());
    });
    await page.setContent(html);
    await page.evaluate((data) => {
      Object.assign(S, data);
      P = S.prefs;
      document.body.dataset.kind = S.kind;
      applyTheme();
      render();
    }, fixture);
    async function view(kind, pageName, w, h, name, extra = {}) {
      await page.setViewportSize({ width: w, height: h });
      await page.evaluate(
        ([kind, id, options]) => {
          document.body.dataset.kind = S.kind = kind;
          ui.detail = '';
          ui.settingsQuery = '';
          if (kind === 'settings') ui.page = id;
          if (kind === 'panel') {
            if (sections[id]) ui.tab = id;
            else ui.detail = id;
          }
          if (kind === 'island') {
            ui.island = id;
            ui.islandOpen = id !== 'closed';
          }
          if (kind === 'command') ui.page = id;
          Object.assign(P, options);
          applyTheme();
          prevRoute = '';
          render();
        },
        [kind, pageName, extra]
      );
      await page.waitForTimeout(180);
      if (kind === 'panel' && name) {
        const needed = await page.evaluate(() =>
          Math.ceil(
            document.querySelector('.frame').getBoundingClientRect().height -
              document.querySelector('.scroll').getBoundingClientRect().height +
              document.querySelector('.content-inner').getBoundingClientRect().height
          )
        );
        await page.setViewportSize({ width: w, height: Math.min(needed, h) });
      }
      if (kind === 'island' && name && pageName !== 'closed') {
        const desired = await page.evaluate(() => expandedHeight(app.firstElementChild));
        await page.setViewportSize({ width: w, height: desired });
      }
      const issues = await page.evaluate(() => {
        const issues = [];
        for (let el of document.querySelectorAll(
          '.row,.pair,.frame,.item,.feature,.settings-inner,.content-inner,.island-inside,.btn,.tabs,.tab,.metric-row,.bundle,.sidebar,.settings-body,.card,.grid2,.grid3'
        )) {
          if (el.clientWidth > 0 && el.scrollWidth > el.clientWidth + 2)
            issues.push([el.className, el.scrollWidth - el.clientWidth, el.textContent.slice(0, 32)]);
        }
        return issues;
      });
      if (issues.length) {
        console.log(kind, pageName, w, h, issues);
        errors.push(kind + ' ' + pageName + ' overflow');
      }
      if (name) await page.screenshot({ animations: 'disabled', path: path.join(out, name + '.png') });
    }
    await view('panel', 'system', 332, 800, 'system');
    await view('panel', 'mixer', 332, 800, 'mixer', { showIntro: false });
    await view('panel', 'system', 380, 900, 'custom', {
      theme: 'light',
      textScale: 110,
      tabLabels: true,
      bottomTabs: true,
      accent: '#7855dd',
      compact: true,
    });
    await view('panel', 'system', 332, 800, 'system-dark', {
      theme: 'dark',
      textScale: 100,
      tabLabels: false,
      bottomTabs: false,
      accent: '#0a84ff',
      compact: false,
    });
    await view('settings', 'features', 910, 680, 'features');
    await view('settings', 'downloads', 885, 675, 'downloads');
    await view('settings', 'general', 850, 700, 'general');
    await view('settings', 'layout', 820, 707, 'layout');
    await view('settings', 'layout', 475, 396, 'layout-narrow');
    if (process.argv.includes('--full')) {
      const { ids, tabs, pages } = await page.evaluate(() => ({
        ids: defs.map((d) => d.id),
        tabs: Object.keys(sections),
        pages: pageList.map((p) => p[0]),
      }));
      for (const name of tabs)
        await view('panel', name, 332, 850, 'tab-' + name, { installed: ids, disabled: [], showIntro: false });
      for (const name of pages) await view('settings', name, 648, 540, 'settings-' + name, { textScale: 120 });
      for (const id of ids) await view('panel', id, 316, 530, id, { textScale: 120, compact: true });
      for (const name of [
        'closed',
        'music',
        'notchAgents',
        'notchTimer',
        'notchCalendar',
        'scratchpad',
        'notchDownloads',
      ]) {
        await view(
          'island',
          name,
          name === 'closed' ? 278 : 390,
          name === 'closed' ? 35 : 350,
          'island-' + name,
          { textScale: 100, compact: false }
        );
      }
      await view('panel', 'notchAgents', 350, 840, 'usage', { usagePeriod: 'month' });
      await view('command', 'radialMenu', 356, 356, 'radial');
      await view('command', 'commandBar', 545, 450, 'command');
      await view('reader', 'reader', 720, 360, 'reader');
    }
    assert.deepEqual(errors, []);
    console.log('UI fixtures passed.');
  } finally {
    await browser.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
