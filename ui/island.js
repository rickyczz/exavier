// SPDX-License-Identifier: GPL-3.0-or-later
const totalTokens = (t) => (t?.input || 0) + (t?.output || 0) + (t?.cache || 0);
const usageStatus = (u) => (u.running ? 'Running' : u.updated ? relative(u.updated) : 'No sessions found');
const chargeTypes = ['input', 'read', 'write', 'output'];
const usd = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD' });
const preciseUsd = new Intl.NumberFormat('en-US', {
  style: 'currency',
  currency: 'USD',
  minimumFractionDigits: 2,
  maximumFractionDigits: 4,
});
function costText(value, detailed = false) {
  if (!known(value)) return '—';
  if (value > 0 && value < (detailed ? 0.0001 : 0.01)) return detailed ? '<$0.0001' : '<$0.01';
  return (detailed ? preciseUsd : usd).format(value);
}
function usageCost(u) {
  const estimated = u.estimatedRecords || 0;
  const reported = u.reportedRecords || 0;
  const covered = estimated + reported;
  const missing = Math.max(0, u.records - covered);
  const amount = covered ? chargeTypes.reduce((sum, k) => sum + (u.estimate?.[k] || 0), u.cost || 0) : null;
  return { estimated, reported, covered, missing, amount };
}
function costRow(u) {
  const { estimated, reported, covered, missing, amount } = usageCost(u);
  const open = ui.expanded.has('costDetails');
  const label = !covered
    ? 'Cost unavailable'
    : !estimated
      ? 'Reported cost'
      : reported
        ? 'Estimated cost'
        : 'Estimated API cost';
  const entries = [
    ['Reported by tool', reported ? u.cost : null],
    ['Input', u.estimate?.input],
    ['Cache reads', u.estimate?.read],
    ['Cache writes', u.estimate?.write],
    ['Output', u.estimate?.output],
  ];
  return `<div class="cost-box">
    <button class="row cost-summary" aria-expanded="${open}" ${action('expand', 'costDetails')}>
      <span class="grow">${label}</span><strong class="num">${esc(costText(amount))}</strong>${fold('costDetails')}
    </button>
    ${covered && (missing || u.issue) ? `<p class="tiny cost-partial">Partial · ${fmt(covered)} of ${fmt(u.records)} records priced${u.issue ? ' · Limited scan' : ''}</p>` : ''}
    ${
      open
        ? `<div class="stack tight cost-detail">
      ${entries
        .filter(([, price], i) => known(price) && (i === 0 || price > 0))
        .map(
          ([name, price]) =>
            `<div class="row between"><span class="muted">${name}</span><b class="num">${esc(costText(price, true))}</b></div>`
        )
        .join('')}
      ${estimated ? '<p class="hint">Estimates use standard text API rates in USD from December 2026. Your plan may cover this usage.</p>' : ''}
      ${reported ? '<p class="hint">Reported amounts come from local records and take priority over estimates.</p>' : ''}
      ${missing ? `<p class="hint">${fmt(missing)} ${missing === 1 ? 'record lacks' : 'records lack'} a supported rate or token breakdown.</p>` : ''}
    </div>`
        : ''
    }
  </div>`;
}
function sourceCost(s) {
  const { amount, estimated, missing } = usageCost(s);
  if (!known(amount)) return '';
  const label = (estimated ? 'Est. ' : '') + costText(amount) + (missing || s.issue ? ' · partial' : '');
  return `<span class="tiny ellipsis">${esc(label)}</span>`;
}
function scopeUsage(row, period) {
  const daily = period === 'day',
    data = daily ? row.daily : period === 'month' ? row.monthly : null;
  const span = data?.totals || (daily ? row.today : row.week) || {};
  const series = data?.series || row.days || [];
  return {
    ...row,
    span,
    series,
    records: data?.records ?? row.records,
    models: data?.models || row.models,
    cost: (data || row).cost,
    reportedRecords: (data || row).reportedRecords || 0,
    estimatedRecords: (data || row).estimatedRecords || 0,
    estimate: (data || row).estimate,
    sessionCount: row.daily?.sessionCount || 0,
    daySessions: daily ? (row.daily?.sessions || []).map((s) => ({ ...s, provider: row.provider })) : [],
  };
}
function combinedUsage(sources) {
  const all = {
    provider: 'All sources',
    files: 0,
    records: 0,
    tracking: 0,
    sessions: [],
    sessionCount: 0,
    daySessions: [],
    running: false,
    today: { input: 0, cache: 0, output: 0 },
    span: { input: 0, cache: 0, output: 0 },
    series: Array(sources[0].series.length).fill(0),
    models: Object.create(null),
    cost: 0,
    reportedRecords: 0,
    estimatedRecords: 0,
    estimate: { input: 0, read: 0, write: 0, output: 0 },
    updated: 0,
  };
  for (const d of sources) {
    all.files += d.files || 0;
    all.records += d.records || 0;
    all.running ||= d.running;
    all.issue ||= d.issue;
    all.updated = Math.max(all.updated, d.updated || 0);
    all.tracking += d.tracking || Number(!!d.running);
    all.sessionCount += d.sessionCount;
    all.daySessions.push(...d.daySessions);
    for (const s of d.sessions || [])
      all.sessions.push({ ...s, model: d.provider + (s.model ? ' · ' + s.model : '') });
    for (const key of ['input', 'cache', 'output'])
      for (const span of ['today', 'span']) all[span][key] += d[span]?.[key] || 0;
    for (let i = 0; i < all.series.length; i++) all.series[i] += d.series?.[i] || 0;
    if (known(d.cost)) all.cost += d.cost;
    all.reportedRecords += d.reportedRecords;
    all.estimatedRecords += d.estimatedRecords;
    for (const k of chargeTypes) all.estimate[k] += d.estimate?.[k] || 0;
    for (const [model, n] of Object.entries(d.models || {})) {
      const k = d.provider + ' · ' + model;
      all.models[k] = (all.models[k] || 0) + n;
    }
  }
  all.daySessions.sort((a, b) => b.last - a.last || b.first - a.first);
  all.sessions.sort((a, b) => b.updated - a.updated);
  all.sessions = all.sessions.slice(0, 6);
  return all;
}
function usageSessions(u) {
  const rows = u.daySessions || [];
  if (!rows.length) return '';
  const visibleCount = ui.temp.daySessionCount || 4;
  const clock = (ts) => new Date(ts * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  return `<div class="card stack tight day-sessions">
    <div class="row between"><b>Today's sessions</b><span class="hint">Local time</span></div>
    ${rows
      .slice(0, visibleCount)
      .map((s, index) => {
        const start = clock(s.first),
          end = clock(s.last);
        const time = s.ungrouped ? 'Ungrouped' : start === end ? start : start + ' – ' + end;
        const { amount, estimated, missing } = usageCost(s);
        const state = !known(amount)
          ? 'Unpriced'
          : (estimated ? 'Estimate' : 'Reported') + (missing ? ' · partial' : '');
        const tokens = totalTokens(s.totals);
        return `<div class="session-entry row">
        ${providerMark(s.provider, 17, 'session-' + index)}
        <div class="session-info grow">
          <b class="num">${time}</b>
          <span class="hint" title="${fmt(tokens)} tokens">${esc(s.provider)} · ${shortNumber(tokens)} tokens</span>
        </div>
        <div class="session-usd"><strong class="num" title="${esc(costText(amount, true))}">${esc(costText(amount))}</strong><span class="tiny">${state}</span></div>
      </div>`;
      })
      .join('')}
    ${rows.length > 4 ? btn(rows.length > visibleCount ? 'Show more sessions' : 'Show fewer', 'sessionCount', rows.length > visibleCount ? 'more' : 'fewer', 'wide s') : ''}
    ${u.sessionCount > rows.length ? `<p class="tiny">Showing the latest ${fmt(rows.length)} of ${fmt(u.sessionCount)} entries. The total includes them all.</p>` : ''}
  </div>`;
}
function usageHistorySummary(sources, provider) {
  const chosen = provider === 'All sources' ? sources : sources.filter((s) => s.provider === provider);
  return `<div class="card stack tight api-history"><b>Usage and cost</b>
    ${[
      ['week', '7 days'],
      ['month', '30 days'],
    ]
      .map(([key, label]) => {
        const rows = chosen.map((s) => scopeUsage(s, key));
        const row = rows.length > 1 ? combinedUsage(rows) : rows[0];
        const { amount, estimated, missing } = usageCost(row);
        const hint = known(amount) && (missing || row.issue) ? 'Partial' : estimated ? 'Est.' : '';
        return `<button class="session-entry row" ${action('segment', 'usagePeriod:' + key)}>
        <span class="session-info grow"><b>${label}</b><span class="hint">${shortNumber(totalTokens(row.span))} tokens</span></span>
        <span class="session-usd"><strong class="num">${esc(costText(amount))}</strong>${hint ? `<span class="tiny">${hint}</span>` : ''}</span>
        ${icon('chevron-right', 13, 'muted')}
      </button>`;
      })
      .join('')}
  </div>`;
}
function usageView(wide = false) {
  if (!active('notchAgents')) return offState('notchAgents');
  const period = P.usagePeriod || 'week',
    label = { day: 'Today', week: '7 days', month: '30 days' }[period];
  const sources = S.usage.filter((d) => P.providers.includes(d.provider)).map((d) => scopeUsage(d, period));
  const choices = sources.length > 1 ? [combinedUsage(sources), ...sources] : sources;
  const current =
    choices.find((d) => d.provider === ui.agent) ||
    sources.find((d) => d.running) ||
    sources.find((d) => d.records) ||
    sources.find((d) => d.files) ||
    sources[0];
  if (!current)
    return empty(
      'bot',
      P.providers.length ? 'Checking local usage…' : 'Choose an AI source',
      P.providers.length
        ? 'Looking for recent session metadata on this PC.'
        : 'Choose the local tools you want Exavier to read.',
      btn(
        P.providers.length ? 'Refresh' : 'Choose sources',
        P.providers.length ? 'usage' : 'settings',
        'agents',
        '',
        'refresh-cw'
      )
    );
  const u = current,
    t = u.today,
    w = u.span,
    l = u.limits || {},
    limits = l.windows || [],
    peak = Math.max(...u.series, 1);
  const ordered = Object.entries(u.models || {}).sort((a, b) => b[1] - a[1]);
  const today = new Date();
  const formatPeriod = (m) =>
    m === 10080
      ? 'Weekly'
      : m === 1440
        ? 'Daily'
        : m > 0 && m % 1440 === 0
          ? m / 1440 + ' days'
          : m > 0 && m % 60 === 0
            ? m / 60 + ' hours'
            : m
              ? m + ' minutes'
              : 'Reported limit';
  const dense = period !== 'week';
  const days = u.series
    .map((n, i) => {
      const d = new Date(today);
      d.setDate(d.getDate() - u.series.length + i + 1);
      const date = period === 'day' ? String(i).padStart(2, '0') + ':00' : d.toLocaleDateString();
      const axis = dense ? '' : esc(d.toLocaleDateString(undefined, { weekday: 'narrow' }));
      return `<div title="${attr(date + ' · ' + fmt(n) + ' tokens')}"><span><i style="height:${n ? Math.max(6, (n * 100) / peak) : 0}%"></i></span>${axis}</div>`;
    })
    .join('');
  const status = u.issue ? 'Some local records were unavailable or outside the scan limit.' : '';
  const controls = `<div class="row">
   <button aria-haspopup="dialog" class="source-trigger row grow" ${action('chooseSource', u.provider, 'AI source · ' + u.provider)}>${providerMark(u.provider, 19, 'trigger')}<b class="grow ellipsis">${esc(u.provider)}</b>${u.running ? '<span class="status-light live"></span>' : ''}${icon('chevrons-up-down', 14, 'muted')}</button>
    ${tool('refresh-cw', 'Refresh local usage', 'usage')}
    ${wide ? '' : tool('settings-2', 'AI usage settings', 'settings', 'agents')}</div>`;
  return `<div class="stack usage ${wide ? 'wide' : ''}">${controls}
    ${segment('usagePeriod', period, [
      ['day', 'Today'],
      ['week', '7 days'],
      ['month', '30 days'],
    ])}
    ${
      u.provider === 'All sources'
        ? `<div class="card stack tight"><b>${label} by source</b>${sources
            .map(
              (s) => `<button class="row source-meter" ${action('source', s.provider)}>
      ${providerMark(s.provider, 17, 'meter')}<span class="grow ellipsis">${esc(s.provider)}</span>
      ${s.running ? '<span class="status-light live"></span>' : ''}
      <span class="source-values num"><span>${s.files ? shortNumber(totalTokens(s.span)) : '—'}</span>${sourceCost(s)}</span>
      ${icon('chevron-right', 13, 'muted')}</button>`
            )
            .join('')}</div>`
        : ''
    }
    ${
      u.running || u.files
        ? `<div class="card stack tight">
      <div class="row"><span class="status-light ${u.running ? 'live' : ''}"></span>
        <b class="ellipsis grow" title="${attr(u.model)}">${esc(u.model || u.provider)}</b><span class="hint">${esc(usageStatus(u))}</span></div>
      ${u.project ? `<div class="hint ellipsis">${esc(u.project)}</div>` : ''}
      ${
        u.records
          ? `${costRow(u)}
      <div class="token-totals ${dense ? 'long-period' : ''}">
      <div><div class="hint">${period === 'day' ? 'Sessions' : 'Today'}</div><strong title="${period === 'day' ? fmt(u.sessionCount) + ' sessions' : fmt(totalTokens(t)) + ' tokens'}">${shortNumber(period === 'day' ? u.sessionCount : totalTokens(t))}</strong></div>
      <div><div class="hint">${label}</div><strong title="${fmt(totalTokens(w))} tokens">${shortNumber(totalTokens(w))}</strong></div>
      <div class="week-bars">${days}</div></div>
      <div class="token-types">${[
        ['Input', 'input'],
        ['Cached', 'cache'],
        ['Output', 'output'],
      ]
        .map(
          ([title, k]) =>
            `<div><span class="hint">${title}</span><b title="${fmt(w[k])}">${shortNumber(w[k])}</b></div>`
        )
        .join('')}</div>
      <p class="tiny">${period === 'day' ? 'Hourly usage' : 'Daily usage'} · ${label}</p>`
          : '<p class="hint">No token counts were reported for this period.</p>'
      }
    </div>`
        : empty(
            'bot',
            'No ' + u.provider + ' sessions',
            'Use this tool locally, then refresh. Only supported usage records on this PC are counted.'
          )
    }
    ${
      period === 'day'
        ? usageSessions(u) +
          usageHistorySummary(
            S.usage.filter((d) => P.providers.includes(d.provider)),
            u.provider
          )
        : ''
    }
    ${
      period !== 'day' && u.sessionCount
        ? `<button class="card row day-link" ${action('segment', 'usagePeriod:day')}>
      ${icon('clock', 15, 'blue')}<span class="grow">Today's sessions</span><b class="num">${fmt(u.sessionCount)}</b>${icon('chevron-right', 13, 'muted')}
    </button>`
        : ''
    }
    ${u.tracking > 1 && period !== 'day' ? `<div class="card stack tight"><b>${u.tracking} active sessions</b>${(u.sessions || []).map((s) => `<div class="row"><span class="status-light live"></span><div class="grow"><div class="ellipsis">${esc(s.model || u.provider)}</div>${s.project ? `<span class="hint ellipsis">${esc(s.project)}</span>` : ''}</div><span class="tiny">${relative(s.updated)}</span></div>`).join('')}</div>` : ''}
    ${
      limits.length
        ? `<div class="card stack tight">
      <div class="row between"><b>Plan limits</b><span class="tag">${esc(cap(l.plan) || u.provider)}</span></div>
      ${limits
        .map((a) => {
          const reset = a.reset > 0,
            newer = reset && a.reset <= now();
          return `<div class="stack tight"><div class="row between"><span>${formatPeriod(a.minutes)}</span><b class="num">${pct(a.used)} used</b></div>
          ${meter(a.used, newer ? 'var(--muted)' : a.used > 90 ? 'var(--orange)' : 'var(--accent)')}
          ${reset ? `<p class="hint">${newer ? 'Previous period · Waiting for new data' : 'Resets in ' + duration(a.reset - now())}</p>` : ''}</div>`;
        })
        .join('')}
      <span class="tiny">Last reported · ${esc(relative(l.observed))}</span>
    </div>`
        : ''
    }
    ${
      ordered.length && (wide || ordered.length > 1)
        ? `<div class="card stack tight"><b>Models · ${label}</b>${ordered
            .slice(0, 8)
            .map(
              ([model, n]) =>
                `<div class="row"><span class="ellipsis grow" title="${attr(model)}">${esc(model)}</span><span class="num muted">${shortNumber(n)}</span></div>`
            )
            .join('')}</div>`
        : ''
    }
    ${status ? `<p class="hint">${esc(status)}</p>` : ''}
    <p class="tiny">Local estimates from ${fmt(u.records || 0)} usage records. Account totals can differ.</p>
  </div>`;
}
function islandChoices() {
  const choices = (P.islandSections || []).filter(
    (id) => installed(id) && (active(id) || id === 'notchAgents') && islandOptions.includes(id)
  );
  return choices.length > 1 && !S.media.available ? choices.filter((id) => id !== 'music') : choices;
}
function runningAgent() {
  return S.usage.find((u) => u.running && P.providers.includes(u.provider));
}
function islandActivities() {
  if (!P.islandActivity) return [];
  const items = islandChoices();
  const activities = [];
  if (items.includes('music') && S.media.available && S.media.playing) activities.push('music');
  if (items.includes('notchTimer') && (S.timers.running || S.timers.paused)) activities.push('notchTimer');
  if (items.includes('notchAgents') && active('notchAgents') && runningAgent())
    activities.push('notchAgents');
  return activities;
}
const idleGlances = {
  clock: () => `<span class="num" data-clock="local"></span>`,
  system: () => icon('cpu', 15) + `<b class="num ellipsis">${pct(S.stats.cpu)}</b>`,
  network: () =>
    icon('arrow-down', 14) + `<span class="num ellipsis">${bytes(S.stats.network?.down)}/s</span>`,
  volume: () =>
    icon(S.audio.out?.mute ? 'volume-x' : 'volume-2', 15) +
    `<span class="num">${pct(S.audio.out?.volume)}</span>`,
  awake: () =>
    icon('moon', 15, S.timers.awake ? 'blue' : '') + `<span>${S.timers.awake ? 'Awake' : 'Idle'}</span>`,
  mark: () => '',
};
const glanceSource = { system: 'monitorCPU', network: 'monitorNetwork', volume: 'mixer', awake: 'keepAwake' };
function currentGlance() {
  const id = glanceSource[P.islandGlance];
  return (!id || active(id)) && Object.hasOwn(idleGlances, P.islandGlance) ? P.islandGlance : 'clock';
}
function collapsedWidth() {
  const live = islandActivities();
  const extra = Math.max(0, Math.round((P.textScale - 100) * 0.8)) - (P.islandLocked ? 16 : 0);
  if (live.length > 1) {
    const width = !live.includes('music')
      ? 286
      : live.length === 3
        ? 384
        : live.includes('notchTimer')
          ? 344
          : 328;
    return Math.min(P.islandWidth, width + extra);
  }
  const amount =
    { music: 278, notchTimer: 200, notchAgents: 216 }[live[0]] ||
    { mark: 94, network: 211, clock: 174 }[currentGlance()] ||
    166;
  return amount + extra;
}
const grip = () =>
  P.islandLocked
    ? ''
    : `<span class="island-grip" data-drag title="Drag the island anywhere">${icon('grip-vertical', 15)}</span>`;
const restorePanel = () =>
  `<button class="restore-panel" ${action('showPanel', '', 'Open Exavier panel')}><span class="wordmark">${MARK}</span></button>`;
function activityLabel(id) {
  if (id === 'music') return S.media.title || S.media.app || 'Now playing';
  if (id === 'notchAgents') return runningAgent()?.provider || 'AI usage';
  return (S.timers.stopwatch ? 'Stopwatch' : 'Timer') + (S.timers.paused ? ' paused' : '');
}
function compactActivity(id, multiple, primary) {
  const label = activityLabel(id);
  if (id === 'music') {
    const live = active('notchLiveEqualizer');
    const bars = live
      ? levels.map((n) => `<i style="height:${2 + n * 0.16}px"></i>`).join('')
      : '<i></i>'.repeat(5);
    return (
      cover(S.media) +
      `<b class="grow ellipsis">${esc(label)}</b><span class="equalizer ${live ? 'live-meter' : 'playing'}" aria-hidden="true">${bars}</span>`
    );
  }
  if (id === 'notchTimer')
    return (
      icon(S.timers.paused ? 'pause' : 'timer', 15, 'blue') +
      `<b class="num" data-clock="timer">${clockTime(timerSeconds())}</b>`
    );
  return (
    providerMark(label, 17) +
    (multiple && !primary ? '' : `<b class="grow ellipsis">${esc(label)}</b>`) +
    '<span class="status-light live"></span>'
  );
}
function compactIsland() {
  const activities = islandActivities();
  const multiple = activities.length > 1;
  const main = activities.length
    ? activities
        .map((id, i) => {
          const primary = i === 0 || (!activities.includes('music') && id === 'notchAgents');
          const flex = multiple && id === 'notchTimer' ? '' : primary ? 'grow' : '';
          return `<button aria-expanded="false" class="row island-glance ${flex}" ${action('openIsland', id, 'Expand ' + features[id].title + ' · ' + activityLabel(id))}>
          ${compactActivity(id, multiple, primary)}${multiple ? '' : icon('chevron-down', 13, 'muted')}</button>`;
        })
        .join('<span class="activity-divider" aria-hidden="true"></span>')
    : `<button aria-expanded="false" class="row island-glance grow" ${action('openIsland', glanceSource[currentGlance()] || '', 'Expand Dynamic Island')}>${idleGlances[currentGlance()]()}${icon('chevron-down', 13, 'muted')}</button>`;
  return `<div class="small-island row ${multiple ? 'multi' : ''}">${grip()}${restorePanel()}${main}</div>`;
}
// Keep independent controls for the other live tools without duplicating the selected section.
function companion(id) {
  const open = action('islandTab', id, 'Open ' + features[id].title);
  const title = esc(activityLabel(id));
  if (id === 'notchTimer') {
    const t = S.timers;
    return `<div class="activity-row row live-timer">
      <button class="row grow activity-link" ${open}>
        ${icon('timer', 17, 'blue')}<span class="ellipsis">${title}</span>
        <strong class="num" data-clock="timer">${clockTime(timerSeconds())}</strong>
      </button>
      ${tool(t.running ? 'pause' : 'play', t.running ? 'Pause timer' : 'Resume timer', 'timer', t.running ? 'pause' : 'start', 'activity-main')}
      ${tool('rotate-ccw', 'Reset timer', 'timer', 'reset')}
    </div>`;
  }
  if (id === 'music') {
    const m = S.media,
      can = m.can || {};
    return `<div class="activity-row row live-player">
      <button class="row grow activity-link" ${open}>${cover(m)}
        <span class="grow"><b class="ellipsis">${title}</b><span class="tiny ellipsis">${esc(m.artist || m.app)}</span></span>
      </button>
      ${tool('skip-back', 'Previous track', 'media', 'previous', '', 15, !can.previous)}
      ${tool(m.playing ? 'pause' : 'play', m.playing ? 'Pause music' : 'Play music', 'media', 'toggle', 'activity-main', 15, !can.toggle)}
      ${tool('skip-forward', 'Next track', 'media', 'next', '', 15, !can.next)}
    </div>`;
  }
  return `<button class="activity-row row live-agent" ${open}>${providerMark(activityLabel(id), 18, 'activity')}
    <b class="grow ellipsis">${title}</b><span class="status-light live"></span><span class="hint">Running</span>${icon('chevron-right', 14, 'muted')}</button>`;
}
function companions(sections) {
  const live = islandActivities();
  // Pausing via the mini player should leave Play in the same place until collapse.
  const m = S.media;
  if (!m.available || !sections.includes('music') || !P.islandActivity) delete ui.temp.livePlayer;
  else if (live.includes('music') && live.length > 1) ui.temp.livePlayer = m.sourceId;
  else if (ui.temp.livePlayer && ui.temp.livePlayer === m.sourceId && !m.playing && live.length)
    live.unshift('music');
  if (live.length < 2 && !['music', 'notchTimer'].includes(ui.island)) return '';
  return live
    .filter((id) => id !== ui.island && !(ui.island === 'keepAwake' && id === 'notchTimer'))
    .map(companion)
    .join('');
}
function island() {
  if (!ui.islandOpen) {
    delete ui.temp.livePlayer;
    return compactIsland();
  }
  const sections = islandChoices();
  if (!sections.includes(ui.island)) ui.island = sections[0] || '';
  const content = {
    music: () => player(true),
    keepAwake: () => awakePage(sections.includes('notchTimer')),
    mixer: () => volumeMixer(true),
    monitorCPU: systemPage,
    monitorNetwork: networkPage,
    notchTimer: timerControls,
    notchCalendar: calendar,
    notchDownloads: downloads,
    notchAccessories: wirelessAccessories,
    scratchpad: notebook,
    notchAgents: usageView,
  }[ui.island];
  const others = companions(sections);
  const available = Math.min(ui.previewWidth || P.islandWidth, innerWidth > 300 ? innerWidth : 640);
  const capacity = Math.max(3, Math.floor((available - (P.islandLocked ? 148 : 168)) / 28));
  const more = sections.length > capacity;
  const shown = more ? sections.slice(0, capacity - 1) : sections;
  if (more && !shown.includes(ui.island)) shown[shown.length - 1] = ui.island;
  const nav =
    shown
      .map((id) =>
        tool(features[id].icon, features[id].title, 'islandTab', id, ui.island === id ? 'is-on' : '', 16)
      )
      .join('') || '<span class="muted">Island</span>';
  return `<section class="big-island"><div class="island-inside">
    <div class="island-tabs row tight">${grip()}${restorePanel()}<nav class="row grow tight" aria-label="Island sections">${nav}${more ? tool('ellipsis', 'All island sections', 'moreIsland') : ''}</nav>
      ${tool('settings-2', 'Island settings', 'settings', 'island', '', 14) + tool(ui.pinnedIsland ? 'pin-off' : 'pin', ui.pinnedIsland ? 'Unpin' : 'Pin open', 'pinIsland', '', ui.pinnedIsland ? 'is-on' : '', 14) + tool('chevron-up', 'Collapse', 'collapseIsland', '', '', 16)}
    </div>
    ${ui.previewWidth ? `<div class="width-guide" role="status"><b>${ui.previewWidth} px</b></div>` : ''}
    <div class="island-scroll"><div class="stack enter">
      ${ui.island === 'music' ? '' : others}
      ${content ? content() : empty('panel-top', 'Choose island sections', 'Add and rearrange tools in Settings.', btn('Customize', 'settings', 'island', 'primary'))}
      ${ui.island === 'music' ? others : ''}
    </div></div>
  </div></section>`;
}
function moreIsland() {
  modal.innerHTML = `<div class="source-picker stack tight" aria-label="Island sections"><div class="row"><h2 class="grow">Island sections</h2>${tool('x', 'Close', 'cancel')}</div>${islandChoices()
    .map(
      (id) =>
        `<button class="pick-source row" aria-pressed="${id === ui.island}" ${action('islandTab', id)}>${icon(features[id].icon, 17)}<strong class="grow">${esc(features[id].title)}</strong>${ui.island === id ? icon('check', 15, 'blue') : ''}</button>`
    )
    .join('')}</div>`;
  modal.showModal();
  modal.querySelector('[aria-pressed=true]')?.focus();
}
function previewIsland(width) {
  clearTimeout(closeTimer);
  if (width) {
    if (!ui.previewWidth) ui.wasOpen = ui.islandOpen;
    ui.previewWidth = clamp(width, 332, 640);
    ui.islandOpen = true;
  } else if (ui.previewWidth) {
    ui.islandOpen = ui.pinnedIsland || ui.wasOpen;
    ui.previewWidth = null;
  }
  render();
}
let openTimer,
  closeTimer,
  islandHold = 0;
function openIsland(id = '') {
  clearTimeout(closeTimer);
  clearTimeout(openTimer);
  ui.islandOpen = true;
  if (ui.previewWidth) ui.wasOpen = true;
  ui.island = id || islandActivities()[0] || ui.island;
  ui.sub = '';
  if (!islandChoices().includes(ui.island)) ui.island = islandChoices()[0] || '';
  if (ui.island === 'notchAgents' && active(ui.island)) send('usage');
  if (ui.island === 'notchDownloads') send('downloads');
  if (ui.island === 'notchAccessories') send('accessories');
  render();
  requestAnimationFrame(() =>
    app.querySelector('.island-tabs nav .is-on')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  );
}
function collapseIsland() {
  clearTimeout(closeTimer);
  clearTimeout(openTimer);
  ui.islandOpen = false;
  ui.pinnedIsland = false;
  islandHold = performance.now() + 650;
  if (P.islandMode !== 'always') send('dismissIsland');
  render();
}
function leaveIsland() {
  clearTimeout(openTimer);
  clearTimeout(closeTimer);
  if (S.kind !== 'island' || !ui.islandOpen || ui.pinnedIsland || ui.previewWidth) return;
  closeTimer = setTimeout(() => {
    if (
      ui.pinnedIsland ||
      modal.open ||
      held ||
      app.matches(':hover') ||
      app.querySelector('textarea:focus,input:focus,select:focus')
    )
      return;
    collapseIsland();
  }, 480);
}

// A bounded expression parser keeps command search independent of script evaluation.
function calculate(expression) {
  const input = expression
    .trim()
    .replaceAll('×', '*')
    .replaceAll('÷', '/')
    .replaceAll('−', '-')
    .replace(/^=\s*/, '');
  if (input.length > 200 || !/^[\d+\-*/.()\s^%]+$/.test(input) || !/[\d)]\s*[-+*/^%]/.test(input))
    return null;
  const tokens = input.match(/(?:\d*\.\d+|\d+\.?|\S)/g) || [];
  let i = 0;
  function primary() {
    if (tokens[i] === '+') {
      i++;
      return primary();
    }
    if (tokens[i] === '-') {
      i++;
      return -primary();
    }
    let n;
    if (tokens[i] === '(') {
      i++;
      n = expressionAt(0);
      if (tokens[i++] !== ')') throw Error('parenthesis');
    } else {
      n = Number(tokens[i++]);
      if (!Number.isFinite(n)) throw Error('number');
    }
    if (tokens[i] === '%') {
      i++;
      n /= 100;
    }
    return n;
  }
  function expressionAt(start) {
    let n = primary(),
      precedence = { '+': 1, '-': 1, '*': 2, '/': 2, '^': 3 };
    while (i < tokens.length && (precedence[tokens[i]] || 0) > start) {
      const op = tokens[i++],
        next = expressionAt(precedence[op] - (op === '^' ? 1 : 0));
      n =
        op === '+'
          ? n + next
          : op === '-'
            ? n - next
            : op === '*'
              ? n * next
              : op === '/'
                ? n / next
                : n ** next;
    }
    return n;
  }
  try {
    const n = expressionAt(0);
    return i === tokens.length && Number.isFinite(n) ? String(Number(n.toPrecision(13))) : null;
  } catch {
    return null;
  }
}
function convert(input) {
  const m = input
    .trim()
    .toLowerCase()
    .match(/^([-+]?\d*\.?\d+)\s*°?([a-z]+)\s*(?:in|to|→|=)\s*°?([a-z]+)$/);
  if (!m) return null;
  const x = Number(m[1]),
    a = m[2],
    b = m[3];
  const units = [
    {
      mm: 0.001,
      cm: 0.01,
      m: 1,
      km: 1000,
      in: 0.0254,
      inch: 0.0254,
      ft: 0.3048,
      feet: 0.3048,
      yd: 0.9144,
      mi: 1609.344,
      miles: 1609.344,
    },
    { mg: 0.001, g: 1, kg: 1000, oz: 28.349523125, lb: 453.59237, lbs: 453.59237 },
    { ms: 0.001, s: 1, sec: 1, min: 60, h: 3600, hr: 3600, d: 86400, days: 86400 },
    { b: 1, kb: 1e3, mb: 1e6, gb: 1e9, tb: 1e12, kib: 1024, mib: 1024 ** 2, gib: 1024 ** 3, tib: 1024 ** 4 },
    { ml: 1, l: 1000, cup: 236.5882365, gal: 3785.411784 },
  ];
  const group = units.find((g) => Object.hasOwn(g, a) && Object.hasOwn(g, b));
  let y;
  if (group) y = (x * group[a]) / group[b];
  else if (/^[cfk]$/.test(a) && /^[cfk]$/.test(b)) {
    const c = a === 'c' ? x : a === 'f' ? ((x - 32) * 5) / 9 : x - 273.15;
    y = b === 'c' ? c : b === 'f' ? (c * 9) / 5 + 32 : c + 273.15;
  }
  return Number.isFinite(y) ? String(Number(y.toPrecision(11))) + ' ' + b : null;
}
function results() {
  const q = ui.query.toLowerCase().trim().slice(0, 200),
    quick = ui.page === 'quickLauncher';
  const list = [];
  const add = (i, name, desc, a, v) => {
    if (list.length < 80) list.push({ i, name, desc, a, v });
  };
  const favorites = P.favorites.filter(
    (id) => active(id) && !['quickLauncher', 'commandBar', 'radialMenu'].includes(id)
  );
  const match = (...items) => !q || q.split(/\s+/).every((w) => items.join(' ').toLowerCase().includes(w));
  const calculated = calculate(q) ?? convert(q);
  if (calculated != null && active('commandBar'))
    add('calculator', calculated, 'Copy result', 'copyResult', calculated);
  const ordered = [...new Set([...favorites, ...(quick ? [] : defs.map((f) => f.id))])];
  for (const id of ordered) {
    if (!installed(id) || id === 'commandBar' || (quick && id === 'quickLauncher')) continue;
    const f = features[id];
    if (!match(f.title, f.desc, f.group, id)) continue;
    add(
      f.icon,
      f.title,
      active(id) ? f.group : 'Turn on',
      directLaunch[id] && active(id) ? 'launch' : 'tool',
      directLaunch[id] && active(id) ? directLaunch[id] : id
    );
  }
  if (!quick && q) {
    if (active('textSnippets'))
      S.lib.snippets.forEach((s, i) => {
        if (match(s.title)) add('text-cursor-input', s.title, 'Copy snippet', 'insertSnippet', i);
      });
    if (active('scratchpad'))
      S.lib.notes.forEach((n, i) => {
        if (match(n.title, n.text.slice(0, 4000)))
          add('notebook-pen', n.title || 'Note ' + (i + 1), 'Open note', 'openNote', i);
      });
    if (active('clipboardHistory'))
      S.clipboard.forEach((c, i) => {
        if (match(c.text.slice(0, 4000)))
          add('clipboard', c.text.slice(0, 130), 'Copy from history', 'copyClip', i);
      });
    if (active('switcher'))
      for (const w of S.windows)
        if (match(w.title)) add('app-window', w.title, 'Switch window', 'window', 'activate:' + w.id);
  }
  if (!quick && match('settings preferences install features'))
    add('settings', 'Settings', 'Choose features', 'settings', 'features');
  return list;
}
function radialView() {
  const items = P.favorites
    .filter((id) => active(id) && !['quickLauncher', 'commandBar', 'radialMenu'].includes(id))
    .slice(0, 8);
  ui.searchIndex = clamp(ui.searchIndex, 0, Math.max(0, items.length - 1));
  const selected = features[items[ui.searchIndex]];
  const ring = items
    .map((id, i) => {
      const f = features[id],
        a = (Math.PI * 2 * i) / items.length,
        x = 50 + 34 * Math.sin(a),
        y = 50 - 34 * Math.cos(a);
      return `<button class="radial-choice ${i === ui.searchIndex ? 'selected' : ''}" data-result="${i}" style="left:${x}%;top:${y}%" ${action(directLaunch[id] ? 'launch' : 'tool', directLaunch[id] || id, i + 1 + ' · ' + f.title)}>
      ${icon(f.icon, 23)}<small>${i + 1}</small></button>`;
    })
    .join('');
  return `<div class="radial-wheel" role="group" aria-label="Radial menu">
    <div class="radial-track"></div>${ring}
    <div class="wheel-label">
    <span class="tiny">${items.length ? '1 – ' + items.length + '  ·  Enter' : 'Favorites'}</span>
    <strong aria-live="polite">${esc(selected?.title || 'Add tools')}</strong>
    <div class="row">${tool('settings', 'Edit favorites', 'settings', 'utilities') + tool('x', 'Close · Esc', 'hide')}</div>
    </div></div>`;
}
function commandView() {
  if (ui.page === 'radialMenu') return radialView();
  const quick = ui.page === 'quickLauncher',
    items = results();
  ui.searchIndex = clamp(ui.searchIndex, 0, Math.max(0, items.length - 1));
  const rows = items
    .map(
      (
        { i, name, desc, a, v },
        j
      ) => `<button data-result="${j}" class="choice ${ui.searchIndex === j ? 'selected' : ''}" ${action(a, v, name)}>
      ${icon(i, quick ? 21 : 18)}<strong class="ellipsis grow">${esc(name)}</strong>
      ${quick ? '' : `<span class="hint ellipsis">${esc(desc)}</span>${j === ui.searchIndex ? icon('corner-down-left', 14, 'muted') : ''}`}
    </button>`
    )
    .join('');
  return `<section class="command-shell"><div class="command ${quick ? 'quick' : ''}"><header class="row" data-drag>${search('query', quick ? 'Search favorites' : 'Search tools, windows, notes or calculate…', ui.query)}${tool('x', 'Close · Esc', 'hide')}</header>
    <div class="command-scroll"><div class="choices">${rows || empty('search', quick ? 'No matching favorites' : 'No matches', 'Try another search.', btn(quick ? 'Edit favorites' : 'Browse features', 'settings', quick ? 'utilities' : 'features'))}</div></div>
    <div class="command-bottom row"><button class="row" ${action('settings', quick ? 'utilities' : 'features')}>${icon('settings', 14)}${quick ? 'Edit favorites' : 'Features'}</button>
    <div class="grow"></div><span>↑ ↓ Move</span><span>↵ Select</span><kbd>Esc</kbd></div></div></section>`;
}

const levels = [0, 0, 0, 0, 0];
function drawLevel(v) {
  levels.shift();
  levels.push(clamp(v, 0, 100));
  if (!v) levels.fill(0);
  app.querySelectorAll('.live-meter i').forEach((el, i) => {
    el.style.height = 2 + levels[i] * 0.16 + 'px';
  });
}
let gestureLast = 0,
  gestureStep = 0,
  gestureX = 0,
  gestureY = 0;
app.addEventListener(
  'wheel',
  (e) => {
    if (
      S.kind !== 'island' ||
      !active('notchGestures') ||
      modal.open ||
      e.ctrlKey ||
      e.target.closest('textarea,select,input,.island-scroll')
    )
      return;
    const ms = performance.now(),
      scale = e.deltaMode === 1 ? 16 : 1;
    if (ms - gestureLast > 240) {
      gestureX = 0;
      gestureY = 0;
      gestureStep = 0;
    }
    gestureLast = ms;
    if (gestureStep) return;
    gestureX += (e.deltaX || (e.shiftKey ? e.deltaY : 0)) * scale;
    gestureY += e.shiftKey ? 0 : e.deltaY * scale;
    if (Math.max(Math.abs(gestureX), Math.abs(gestureY)) < 26) return;
    gestureStep = 1;
    e.preventDefault();
    if (Math.abs(gestureX) > Math.abs(gestureY)) {
      if (ui.islandOpen) {
        const ids = islandChoices(),
          idx = ids.indexOf(ui.island);
        if (ids.length > 1) openIsland(ids[(idx + (gestureX > 0 ? 1 : -1) + ids.length) % ids.length]);
      } else if (islandActivities().includes('music')) {
        const action = gestureX > 0 ? 'next' : 'previous';
        if (S.media.can?.[action]) send('media', { action, source: S.media.sourceId });
      }
    } else if (gestureY > 0 && !ui.islandOpen) openIsland();
    else if (gestureY < 0 && ui.islandOpen) collapseIsland();
  },
  { passive: false }
);
