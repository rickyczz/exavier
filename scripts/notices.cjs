// SPDX-License-Identifier: GPL-3.0-or-later
// Pass the JSON emitted by "cargo metadata --format-version 1 --locked
// --filter-platform <triple>". Paths in metadata stay local to the build.
const fs = require('node:fs'),
  path = require('node:path');
const [input, destination] = process.argv.slice(2);
if (!input || !destination) throw Error('Pass the metadata JSON and output file names.');
const metadata = JSON.parse(fs.readFileSync(input, 'utf8').replace(/^\uFEFF/, ''));
const packages = metadata.packages
  .filter((p) => p.source)
  .sort((a, b) => a.name.localeCompare(b.name, 'en') || a.version.localeCompare(b.version, 'en'));
const texts = new Map(),
  index = [];
function collect(file) {
  const value = fs.readFileSync(file, 'utf8').replaceAll('\r\n', '\n').trim();
  if (!value) throw Error('Empty file ' + file);
  if (!texts.has(value)) texts.set(value, texts.size + 1);
  return texts.get(value);
}
for (const p of packages) {
  const dir = path.dirname(p.manifest_path);
  const files = fs
    .readdirSync(dir, { withFileTypes: true })
    .filter((e) => e.isFile() && /^(licen[sc]e|copying|copyright|notice)/i.test(e.name))
    .map((e) => path.join(dir, e.name))
    .sort();
  if (!files.length && p.name === 'rrule' && p.version === '0.14.0') files.push('licenses/RRule-MIT.txt');
  if (!files.length && p.name.startsWith('webview2-com')) files.push('licenses/WebView2-Rust.txt');
  if (!files.length && p.name.startsWith('winapi-')) files.push('licenses/Winapi.txt');
  if (!files.length) throw Error('Missing license for ' + p.name);
  const ids = [...new Set(files.map(collect))].map((v) => '[' + v + ']');
  index.push(
    `${p.name} ${p.version}    ${p.license}    ${ids.join(' ')}\n  https://crates.io/crates/${p.name}/${p.version}`
  );
}
const output = [
  'Rust package notices for Exavier',
  '',
  'Includes build and test packages for completeness. Identical texts are listed once.',
  'For packages with a choice of licenses, applicable alternatives are shown.',
  '',
  ...index,
  '',
  ...[...texts].map(([text, id]) => '='.repeat(72) + '\n[' + id + ']\n\n' + text + '\n'),
].join('\n');
fs.writeFileSync(destination, output + '\n', 'utf8');
console.log(packages.length + ' Rust packages, ' + texts.size + ' separate license texts.');
