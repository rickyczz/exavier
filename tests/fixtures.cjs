// Synthetic data only. Run this against a local Edge installation.
const { chromium } = require('playwright');
const fs = require('node:fs'),
  path = require('node:path');
const read = (p) => fs.readFileSync(p, 'utf8');
const assert = require('node:assert/strict');
const out = path.resolve('test-output');
fs.mkdirSync(out, { recursive: true });
const P = JSON.parse(read('.build/defaults.json').replace(/^\uFEFF/, ''));
const join = (names) =>
  names
    .filter((f) => fs.existsSync('ui/' + f))
    .map((f) => read('ui/' + f))
    .join('\n');
const html = read('ui/index.html')
  .replace('%%STYLE%%', () => join(['base.css', 'panel.css', 'settings.css', 'tools.css', 'island.css']))
  .replace('%%MARK%%', () => read('ui/mark.svg').replace(/\n/g, ''))
  .replace('%%ICONS%%', () => read('ui/icons.json'))
  .replace('%%CATALOG%%', () => read('ui/catalog.json'))
  .replace('%%SCRIPTS%%', () =>
    join([
      'common.js',
      'providers.js',
      'panel.js',
      'sound.js',
      'settings.js',
      'preferences.js',
      'tools.js',
      'island.js',
      'events.js',
    ])
  );
const fixture = {
  prefs: P,
  kind: 'panel',
  version: '1.0.0',
  stats: {
    cores: 12,
    threads: 20,
    frequency: 3100,
    chip: 'Intel(R) Core(TM) i7-14700K',
    cpu: 24,
    gpu: 38,
    used: 12.4 * 1024 ** 3,
    total: 32 * 1024 ** 3,
    memory: 39,
    uptime: 23645,
    power: { battery: 82, ac: false, seconds: 11700 },
    network: {
      down: 2374912,
      up: 61597,
      received: 450865584,
      sent: 1484153,
    },
    disks: [{ name: 'Windows', mount: 'C:\\', type: 'NTFS', total: 1000 * 1024 ** 3, free: 229 * 1024 ** 3 }],
  },
  history: {},
  priorities: {
    outputPriority: {
      current: 'd1',
      preferred: 'd2',
      devices: [
        { id: 'd1', name: 'Speakers' },
        { id: 'd2', name: 'Wireless headphones' },
      ],
    },
    inputPriority: { current: 'm1', preferred: 'm1', devices: [{ id: 'm1', name: 'USB microphone' }] },
  },
  audio: {
    out: {
      name: 'Speakers (High Definition Audio)',
      id: 'd1',
      devices: [{ name: 'Speakers (High Definition Audio)', id: 'd1' }],
      volume: 39,
      mute: false,
    },
    mic: { name: 'USB microphone', volume: 61, mute: false },
    apps: ['Discord', 'Spotify', 'Vivaldi'].map((name, i) => ({
      name,
      id: 'a' + i,
      device: 'Speakers (High Definition Audio)',
      mute: false,
      volume: [22, 85, 48][i],
      active: i === 1,
    })),
  },
  media: {
    sourceId: 'app-0123456789abcdef',
    sources: [{ id: 'app-9876543210abcdef', name: 'Media Player' }],
    available: true,
    app: 'Spotify',
    isSpotify: true,
    spotify: true,
    title: 'Evening in Oslo',
    artist: 'Demo session',
    duration: 251,
    pos: 99,
    playing: true,
    can: { toggle: true, next: true, previous: true, seek: true, shuffle: true, repeat: true },
    repeat: 'none',
  },
  encoder: { bytes: 38893844, size: 105423872, installed: true, exists: true },
  speech: { bytes: 55203527 },
  usage: [
    {
      provider: 'Codex',
      model: 'gpt-5.4',
      today: { input: 17210, output: 4621, cache: 90510 },
      week: { input: 342110, cache: 302110, output: 62012 },
      files: 8,
      records: 54,
      updated: Date.now() / 1000,
      days: [70000, 118000, 150000, 92000, 73000, 54000, 112341],
      running: true,
      models: { 'gpt-5.4': 706232 },
      limits: {
        plan: 'Plus',
        observed: Date.now() / 1000,
        windows: [
          { minutes: 300, used: 26, reset: Date.now() / 1000 + 3478 },
          { minutes: 10080, used: 41, reset: Date.now() / 1000 + 123457 },
        ],
      },
    },
  ],
  timers: { duration: 1500, stopwatch: false },
  windows: [{ id: 'a123', title: 'Example window — Work document', app: 'Editor', display: 1 }],
  lib: {
    notes: [{ title: 'Example note', text: '## Heading\n\nSample text.' }],
    script: 'Testing the reader with [a pause] some example words. ',
    snippets: [],
  },
};
const u = fixture.usage[0];
u.days = [70000, 118000, 150000, 92000, 73000, 90891, 112341];
u.daily = {
  records: 12,
  totals: u.today,
  models: { 'gpt-5.4': 112341 },
  series: [...Array(8).fill(0), 22830, 34730, 43500, 11281, ...Array(12).fill(0)],
};
const older = Array.from({ length: 23 }, (_, i) => 73000 + ((i * 7919) % 18001) - 8000);
older[older.length - 1] += 1699000 - older.reduce((a, b) => a + b, 0);
u.monthly = {
  records: 201,
  totals: { input: 1077110, cache: 1094110, output: 234012 },
  models: { 'gpt-5.4': 2405232 },
  series: [...older, ...u.days],
};
const localTime = (h, min) => {
  const d = new Date();
  d.setHours(h, min, 0, 0);
  return Math.floor(d.getTime() / 1000);
};
u.daily.sessions = [
  {
    first: localTime(11, 2),
    last: localTime(11, 18),
    records: 5,
    totals: { input: 8000, cache: 45000, output: 2100 },
  },
  {
    first: localTime(10, 8),
    last: localTime(10, 39),
    records: 4,
    totals: { input: 5200, cache: 30000, output: 1500 },
  },
  {
    first: localTime(8, 21),
    last: localTime(9, 14),
    records: 3,
    totals: { input: 4010, cache: 15510, output: 1021 },
  },
];
u.daily.sessionCount = u.daily.sessions.length;
// Synthetic short prompts. The weekly total combines many small requests.
for (const item of [u, u.daily, u.monthly, ...u.daily.sessions]) {
  const t = item.totals || u.week;
  item.estimatedRecords = item.records;
  item.estimate = {
    input: (t.input * 2.5) / 1e6,
    read: (t.cache * 0.25) / 1e6,
    write: 0,
    output: (t.output * 15) / 1e6,
  };
}
for (const [j, key] of ['cpu', 'memory', 'gpu', 'battery', 'down', 'up'].entries())
  fixture.history[key] = Array.from({ length: 72 }, (_, i) =>
    key === 'battery'
      ? 81 + Math.floor((72 - i) / 25)
      : key === 'memory'
        ? 39 + Math.sin(i / 2) * 2
        : Math.max(
            1,
            14 +
              Math.sin(i / 8 + j) * 8 +
              Math.cos(i * 9.4 + j) * 6 +
              Math.sin(i * 39.2) * 4 +
              (i === 43 || i === 45 || i === 60 ? 24 : 0)
          )
  );
for (const key of ['down', 'up'])
  fixture.history[key] = fixture.history[key].map((n) => Math.round((n * fixture.stats.network[key]) / 19));
module.exports = { chromium, fs, path, assert, out, P, html, fixture };
