// SPDX-License-Identifier: GPL-3.0-or-later
// A single installed extension, missing parent feature, or a fully hidden tab
// list must always keep the recovery path and native footer available.
const { chromium, fixture, html, assert, fs } = require('./fixtures.cjs');
(async () => {
  const b = await chromium.launch({
    channel: 'msedge',
    headless: true,
    args: ['--no-first-run', '--disable-background-networking'],
  });
  try {
    const ctx = await b.newContext({
      viewport: { width: 316, height: 380 },
      offline: true,
      reducedMotion: 'reduce',
    });
    const page = await ctx.newPage();
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await page.setContent(html);
    const data = await page.evaluate((f) => {
      Object.assign(S, f);
      P = S.prefs;
      document.body.dataset.kind = S.kind = 'panel';
      const issues = [],
        summaries = {},
        activeOff = [];
      let n = 0;
      const run = (id, items, disabled = [], hidden = [], mode = 0) => {
        Object.assign(P, {
          installed: items,
          disabled,
          hidden,
          showIntro: false,
          textScale: 130,
          tabLabels: true,
          theme: mode ? 'light' : 'dark',
          compact: mode === 1,
          bottomTabs: mode === 1,
          livePreviews: false,
        });
        let tab = features[id]?.section || 'system';
        ui.tab = tab;
        ui.detail = '';
        prevRoute = '';
        applyTheme();
        render();
        const bytes = document.querySelector('.content-inner').textContent.trim();
        if (!bytes) issues.push([id, 'empty']);
        if (items.length === 1 && !disabled.length) {
          summaries[id] = bytes.slice(0, 80);
          if (/These features are off|No visible utilities|Your panel is empty/.test(bytes)) activeOff.push(id);
        }
        const foot = document.querySelector('footer');
        const visible = foot.querySelector('button[data-a="settings"]');
        if (
          !visible ||
          foot.getBoundingClientRect().bottom > innerHeight + 1 ||
          !(visible.getBoundingClientRect().width > 0)
        )
          issues.push([id, 'no settings']);
        const overlaps = (one, two) => one.getBoundingClientRect().bottom > two.getBoundingClientRect().top + 1;
        const content = document.querySelector('.scroll');
        if (overlaps(content, foot) || overlaps(document.querySelector('header'), content))
          issues.push([id, 'overlap']);
        if (
          document.querySelector('.frame').scrollWidth > innerWidth + 1 ||
          document.querySelector('.content-inner').scrollWidth >
            document.querySelector('.content-inner').clientWidth + 1
        )
          issues.push([id, 'width']);
        for (const el of document.querySelectorAll('button[data-a="tool"]')) {
          if (!items.includes(el.dataset.v)) issues.push([id, 'uninstalled tool', el.dataset.v]);
        }
        n++;
      };
      const full = defs.map((x) => x.id);
      for (let m of [0, 1]) {
        run('empty', [], [], [], m);
        run('hidden', full, [], P.order, m);
        for (const f of defs) {
          run(f.id, [f.id], [], [], m);
          run(f.id, [f.id], [f.id], [], m);
          run(
            f.id,
            full.filter((s) => s !== f.id),
            [],
            [],
            m
          );
        }
      }
      run('empty', []);
      return { issues, summaries, activeOff: [...new Set(activeOff)], n };
    }, fixture);
    if (data.issues.length || data.activeOff.length || errors.length)
      console.log('Issues', data.issues.slice(0, 12), data.activeOff, errors);
    fs.writeFileSync('test-output/partial-installs.json', JSON.stringify(data, null, 2));
    await page.getByRole('button', { name: 'Edit layout', exact: true }).click({ timeout: 2500 });
    await page.locator('footer button[data-a="settings"]').click({ timeout: 2500 });
    assert.deepEqual(errors, []);
    assert.deepEqual(data.issues, []);
    assert.deepEqual(data.activeOff, []);
    console.log(
      data.n +
        ' partial feature configurations passed, including isolated modules, disabled modules and hidden tabs.'
    );
  } finally {
    await b.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
