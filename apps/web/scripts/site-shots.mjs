// Captures the device screens used by the site and the README: boots DT2 in the coupled emulator (`dk:dev`) with the shipped
// modules on the card, and copies four images into public/images: the DIGIKIT menu, ABOUT, MEMORY and the MODULES view. In the store every third module in id order, starting
// with the first, is selected (`*`), and the first by name too, so the MODULES view opens on a loaded module.
// --list prints the module list and does not start the emulator.
import { SITE_DEVICES } from '../src/data/site-devices.mjs';
import { readFileSync, readdirSync, existsSync, mkdirSync, copyFileSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execFileSync } from 'node:child_process';
import { parse } from 'smol-toml';
import { isShipped, shippedDevices, SHIPPED_KINDS } from '../src/data/shipped.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');

const ids = [];
const names = new Map();
for (const kind of SHIPPED_KINDS) {
  const base = join(root, 'modules', kind);
  if (!existsSync(base)) continue;
  for (const author of readdirSync(base, { withFileTypes: true }).filter((e) => e.isDirectory())) {
    for (const e of readdirSync(join(base, author.name), { withFileTypes: true })) {
      const dir = `modules/${kind}/${author.name}/${e.name}`;
      const file = join(root, dir, 'module.toml');
      if (!e.isDirectory() || !existsSync(file)) continue;
      const manifest = parse(readFileSync(file, 'utf8'));
      if (!isShipped(manifest, dir) || !shippedDevices(manifest, SITE_DEVICES).includes('dt2')) continue;
      ids.push(manifest.module.id);
      names.set(manifest.module.id, manifest.module.name.toUpperCase());
    }
  }
}
ids.sort();
// the MODULES list sorts by name: this one is the row under the cursor
const [top] = ids.toSorted((a, b) => (names.get(a) < names.get(b) ? -1 : 1));
const store = ids.map((id, i) => (i % 3 === 0 || id === top ? `${id}*` : id)).join(',');

if (process.argv.includes('--list')) {
  console.log(store);
  process.exit(0);
}

const devDev = join(root, 'tools', 'devtools', 'dk-dev.mjs');
// The DIGIKIT rows are ABOUT, HEALTH, MEMORY, MODULES, then the module pages; NO comes back from a page to the row it was
// opened from. The screen holds five rows: the cursor goes to the second module page for its picture, and back.
const keys = [
  'tap:NO,wait:300,tap:SETTINGS,wait:400,tap:DOWN*8,wait:150,tap:YES,wait:500',
  'tap:DOWN*5,wait:300,shot:digikit,tap:UP*5,wait:300',
  'tap:YES,wait:800,shot:about,tap:NO,wait:400',
  'tap:DOWN*2,tap:YES,wait:800,shot:memory,tap:NO,wait:400',
  'tap:DOWN,tap:YES,wait:800,shot:modules',
].join(',');
// dk:dev (TypeScript, tools/devtools/dk-dev.mjs): the kept daemon that the run starts is ended by --stop
const run = (args) =>
  execFileSync('node', [devDev, 'emulator', '--device', 'dt2', '--store', store, ...args], {
    cwd: root,
    stdio: 'inherit',
  });

try {
  // the runtime logs a view that opens or closes at the error level
  run(['--keys', keys, '--expect-log', 'VIEW_OPENED,VIEW_CLOSED']);
} finally {
  run(['--stop']);
}

const shots = join(root, 'out', 'runs', 'devreload', 'dt2');
const images = join(root, 'apps', 'web', 'public', 'images');
mkdirSync(images, { recursive: true });
for (const name of ['modules', 'digikit', 'about', 'memory'])
  copyFileSync(join(shots, `${name}.png`), join(images, `device-${name}.png`));
