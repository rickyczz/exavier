// Development only. The generated, licensed symbols and app icon are checked in.
const fs = require('node:fs'),
  sharp = require('sharp');
const catalog = JSON.parse(fs.readFileSync('ui/catalog.json', 'utf8'));
const names = new Set([
  ...catalog.map((x) => x[2]),
  ...`
  activity airplay alarm-clock alarm-clock-check align-left antenna app-window archive arrow-down arrow-up arrow-left arrow-right
  arrow-down-to-line arrow-up-down audio-lines battery battery-charging bluetooth book-open box briefcase business calendar
  camera check check-check chevron-down chevron-up chevron-left chevron-right chevrons-up-down circle circle-alert
  circle-check circle-help circle-x circle-pause circle-play clock clock-3 cloud cloud-download code code-2 cog columns-2 columns-3
  command contrast copy corner-down-left credits database delete disc-3 droplets ellipsis ellipsis-vertical eraser ethernet-port expand
  external-link eye eye-off file file-image file-plus file-text files film flip-horizontal folder folder-open folders gauge grip-vertical
  hand hard-drive-download hash heart history house image import info keyboard laptop layers-3 layout-dashboard layout-list library
  link-2 list list-filter loader lock lock-keyhole log-out maximize maximize-2 message-square mic minimize minus monitor-speaker
  moon-star mouse-pointer music music-2 navigation notebook notebook-tabs package package-check package-plus palette panel-left
  panel-top-open pause pencil picture-in-picture pin pin-off play plus power radio refresh-ccw refresh-cw remove-format repeat repeat-1
  reset rotate-ccw save scissors search send settings settings-2 shield shield-check shield-alert shuffle skip-back skip-forward
  slash sliders-vertical smartphone sparkles speaker square square-check square-dashed square-split-horizontal star stopwatch sunrise
  swatch-book system trash trash-2 trending-up type undo unlock upload user-round users video volume volume-1 volume-2 volume-x
  wand-sparkles waves wifi wifi-off wind wrench x zap circle-stop file-down file-up timer-off message-circle more-horizontal
  calculator bot-message-square chart-no-axes-combined book-marked binary git-branch equal battery-full badge-check bolt sun-medium
  fullscreen scan-text square-terminal terminal fingerprint table-2 grid-2x2 grid-3x3 pointer square-mouse-pointer gamepad-2
  brush scroll-text notebook-text sticky-note panels-top-left rows-2 rows-3 files clipboard clipboard-check clipboard-copy
  cloud-off folder-plus volume-off cable alarm-clock-off pointer-off list-checks menu cog rotate-cw step-back step-forward
  battery-medium headset circle-dot shapes bell-off screen-share share-2 captions-off highlighter camera-off focus
  globe-lock remove-format chart-column chart-spline badge-info text-align-start layout-panel-left scan-line picture-in-picture-2
  monitor-up hard-drive-upload circle-plus square-arrow-out-up-right pipette keyboard-music key-round server dot replace
`
    .trim()
    .split(/\s+/),
]);
let icons = {};
for (const k of names) {
  const path = `.build/lucide/package/icons/${k}.svg`;
  if (!fs.existsSync(path)) {
    console.log('Unused or renamed icon:', k);
    continue;
  }
  icons[k] = fs
    .readFileSync(path, 'utf8')
    .split(/<svg[^>]*>/)[1]
    .split('</svg>')[0]
    .trim()
    .replace(/\s+/g, ' ');
}
for (const [, , icon] of catalog) if (!icons[icon]) throw Error(icon);
fs.writeFileSync('ui/icons.json', JSON.stringify(icons));
const mark = fs
  .readFileSync('ui/mark.svg', 'utf8')
  .split(/<svg[^>]*>/)[1]
  .split('</svg>')[0];
async function ico(out, cam) {
  let sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
  let svg = `<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 64 64">
  <defs><linearGradient id="a" x2=".26" y2="1"><stop stop-color="#329bff"/><stop offset="1" stop-color="#0055e1"/></linearGradient></defs>
  ${cam ? '' : '<rect x="2" y="2" width="60" height="60" rx="15" fill="url(#a)"/><rect x="3" y="3" width="58" height="58" rx="14" stroke="#fff" stroke-opacity=".2" fill="none"/>'}
  <g fill="white" stroke="white" stroke-width="${cam ? 2 : 1.1}" stroke-linejoin="round" transform="translate(32,32) scale(${cam ? 1.26 : 1.02},${cam ? 1.54 : 1.28}) translate(-25,-16)">${mark}</g></svg>`;
  let imgs = await Promise.all(sizes.map((n) => sharp(Buffer.from(svg)).resize(n, n).png().toBuffer()));
  let header = Buffer.alloc(6 + 16 * sizes.length);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(sizes.length, 4);
  let offset = header.length;
  for (let i = 0; i < sizes.length; i++) {
    const a = 6 + i * 16;
    header[a] = header[a + 1] = sizes[i] % 256;
    header.writeUInt16LE(1, a + 4);
    header.writeUInt16LE(32, a + 6);
    header.writeUInt32LE(imgs[i].length, a + 8);
    header.writeUInt32LE(offset, a + 12);
    offset += imgs[i].length;
  }
  fs.writeFileSync(out, Buffer.concat([header, ...imgs]));
}
Promise.all([ico('ui/exavier.ico', false), ico('ui/tray.ico', true)]).catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
