// Automated stress matrix. The fixtures deliberately include oversized names,
// maximized text, custom colors and both tab positions.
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
      viewport: { width: 316, height: 380 },
      deviceScaleFactor: 1.25,
    });
    const page = await ctx.newPage();
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => {
      if (m.type() === 'error') errors.push(m.text());
    });
    await page.setContent(html);
    await page.evaluate((f) => {
      Object.assign(S, f);
      P = S.prefs;
      P.disabled = [];
      P.installed = defs.map((d) => d.id);
      const bad = 'A very long name / ' + '長い文字列'.repeat(27) + 'X'.repeat(170);
      Object.assign(S, {
        windows: [{ id: 'test', title: bad, display: 2, canUndo: true }],
        downloads: [{ name: bad, size: 2000, time: now() }],
        programs: [{ name: bad, publisher: bad, version: bad, size: 250000 }],
        shelf: [{ label: bad, file: true }],
        clipboard: [{ text: bad, pin: true }],
        displays: [{ name: bad }],
        brightness: [{ display: 1, name: bad, value: 46 }],
      });
      S.lib.notes = [{ title: bad, text: bad }];
      S.lib.snippets = [{ title: bad, text: bad }];
      S.audio.apps[0].name = bad;
      S.audio.apps[0].canRoute = true;
      S.audio.apps[0].route = '';
      S.audio.out.devices.push({ name: bad, id: 'long' });
      S.priorities.outputPriority.devices[0].name = bad;
      P.outputPriority = [
        ['d1', bad],
        ['unplugged', bad],
      ];
      P.inputPriority = [['m1', 'Microphone']];
      S.stats.chip = bad;
      S.media.title = bad;
      P.layouts = { ['D'.repeat(32)]: { width: 316 } };
      S.usage[0].model = bad;
      S.usage[0].project = bad;
      S.usage[0].models = { [bad]: 123456789 };
      S.lib.script = 'Hello there. Look this way. [Wait] Here we go. '.repeat(100);
    }, fixture);
    let count = 0;
    const failures = [];
    const series = [
      ['panel', 316, 390, 130, 'light', false, true],
      ['panel', 332, 650, 100, 'dark', false, false],
      ['panel', 520, 570, 90, 'light', true, true],
      ['settings', 459, 346, 130, 'dark', true, false],
      ['settings', 580, 505, 130, 'light', false, true],
      ['settings', 800, 585, 100, 'light', false, false],
      ['settings', 1100, 665, 120, 'dark', false, true],
      ['island', 332, 270, 130, 'dark', false, false],
      ['command', 475, 350, 130, 'light', true, false],
      ['reader', 396, 181, 130, 'dark', true, false],
    ];
    for (const [kind, w, h, scale, theme, compact, labels] of series) {
      await page.setViewportSize({ width: w, height: h });
      const result = await page.evaluate(
        ([kind, w, h, scale, theme, compact, labels]) => {
          const list =
            kind === 'panel'
              ? [...Object.keys(sections), ...defs.map((f) => 'tool:' + f.id)]
              : kind === 'settings'
                ? pageList.map((p) => p[0])
                : kind === 'island'
                  ? [...islandOptions, 'closed']
                  : kind === 'command'
                    ? ['quickLauncher', 'commandBar', 'radialMenu']
                    : ['reader'];
          const problems = [];
          const probe = document.createElement('canvas').getContext('2d');
          function check(id) {
            const nodes = app.querySelectorAll(
              '.frame,.scroll,.content-inner,.pair,.row,.control-value,.card,.features-list,.item,.feature,.range-pair,.tab,.tabs,.choices,.command,.sidebar,.category,.settings-inner,.settings-body,.settings,.week,.level,.mixer-row,.device,.subhead,.choice,.bundle,.tag,.layout-row,.segment,.segment button,.control,.button,.btn,.toggle,.device-name,.small-island,.island-tabs,.island-inside,.reader-header,.reader-footer,.token-totals,.token-types,.metric-row,.grid-layout button,.radial-choice,.wheel-label,.layout-picks,.layout-pick,.usage'
            );
            function issue(el, reason) {
              if (problems.some((p) => p[0] === id && p[1] === el.className && p[2] === reason)) return;
              problems.push([id, el.className, reason, el.textContent.trim().slice(0, 35)]);
            }
            for (const n of nodes) {
              const r = n.getBoundingClientRect();
              if (r.width < 1 || r.height < 1) continue;
              if (n.scrollWidth > n.clientWidth + 2 && !n.classList.contains('ellipsis'))
                issue(n, 'overflow ' + (n.scrollWidth - n.clientWidth));
              if (n.matches('button') && n.scrollHeight > n.clientHeight + 2 && !n.classList.contains('clamp'))
                issue(n, 'height ' + (n.scrollHeight - n.clientHeight));
              if (n.matches('.tabs,.row,.pair,.feature,.layout-row,.segment,.grid-layout')) {
                const boxes = [...n.children]
                  .filter((c) => getComputedStyle(c).position !== 'absolute')
                  .map((c) => c.getBoundingClientRect())
                  .filter((r) => r.width > 0 && r.height > 0);
                for (let j = 0; j < boxes.length; j++)
                  for (let i = 0; i < j; i++) {
                    const a = boxes[i],
                      b = boxes[j];
                    if (
                      Math.min(a.right, b.right) > Math.max(a.left, b.left) + 1 &&
                      Math.min(a.bottom, b.bottom) > Math.max(a.top, b.top) + 1
                    )
                      issue(n, 'overlap');
                  }
              }
            }
            for (const sel of app.querySelectorAll('select')) {
              if (
                !sel.clientWidth ||
                sel.matches(
                  '.device-name,[data-k^="device:"],[data-k="note"],[data-k="layout"],[data-k="pref:islandDisplay"]'
                )
              )
                continue;
              const style = getComputedStyle(sel);
              probe.font = style.font;
              const text = sel.selectedOptions[0]?.textContent || '';
              if (
                sel.clientWidth + 3 <
                probe.measureText(text).width +
                  parseFloat(style.paddingLeft) +
                  parseFloat(style.paddingRight) +
                  16
              )
                issue(sel, 'clipped select ' + sel.dataset.k + ' ' + text);
            }
            if (kind === 'reader' && document.querySelector('.reader-body').getBoundingClientRect().height < 42)
              issue(document.querySelector('.reader'), 'reader too short');
            if (kind === 'panel' && document.querySelector('.scroll').getBoundingClientRect().height < 80)
              issue(document.querySelector('.frame'), 'body too short');
          }
          document.body.dataset.kind = S.kind = kind;
          Object.assign(P, {
            width: w,
            theme,
            textScale: scale,
            compact,
            tabLabels: labels,
            bottomTabs: labels,
            showIntro: false,
          });
          applyTheme();
          let extra = 0;
          for (const id of list) {
            prevRoute = '';
            ui.settingsQuery = '';
            ui.page = id;
            ui.island = id;
            ui.islandOpen = id !== 'closed';
            ui.tab = id.startsWith('tool:') ? 'utilities' : id;
            ui.detail = id.startsWith('tool:') ? id.slice(5) : '';
            ui.temp = {};
            render();
            check(id);
            if (['tool:notchAgents', 'notchAgents', 'agents'].includes(id)) {
              for (const period of ['day', 'month']) {
                P.usagePeriod = period;
                render();
                check(id + ' ' + period);
                extra++;
              }
              P.usagePeriod = 'week';
            }
            if (id === 'tool:music') {
              let original = S.media;
              S.media = { available: false };
              render();
              check(id + ' offline');
              extra++;
              S.media = original;
            }
          }
          return { n: list.length + extra, problems };
        },
        [kind, w, h, scale, theme, compact, labels]
      );
      count += result.n;
      if (result.problems.length) failures.push([kind, w, scale, result.problems]);
    }
    console.log(count + ' screens checked at minimum, maximum and default size.');
    require('node:fs').writeFileSync(path.join(out, 'overflows.json'), JSON.stringify(failures, null, 2));
    if (failures.length) {
      for (const [kind, w, s, list] of failures) console.log(kind, w, s, list.length, list.slice(0, 4));
    }
    assert.deepEqual(errors, []);
    assert.equal(failures.length, 0);
  } finally {
    await browser.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
