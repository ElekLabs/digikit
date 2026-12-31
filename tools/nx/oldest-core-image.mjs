// The oldest core image (docs/DEVELOPMENT.md "The oldest core image"): the stock firmware with the core that the commit `oldest` of the record
// `[DEVICE]` in packages/patchkit-module/src/syspkg/cores.toml flashed, the oldest core that today's system package is declared to run on. This file is its one
// owner and recipe.
//
// With each image goes the card of that release (CARD): its system package, modules, services and port file, built at the same commit, as flat
// files `<device>.card.<name>`. An update from that release is tested over them.
//   node tools/nx/oldest-core-image.mjs    each image: from the store out/oldest-core/, built there first when missing, copied to
//                                          dist/bytes/oldest-core/
// The inputs of an image are the commit and the stock image's hash. The build runs in a worktree that only this recipe makes and removes. A
// device with a record and an acceptance stock firmware that cannot be built fails.
import { spawnSync } from 'node:child_process';
import {
  copyFileSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  symlinkSync,
  unlinkSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { CELLS, syxPath } from './device-inputs.mjs';
import { sha256File } from './digest.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
/** The patch set that the Firmware page flashes. */
const PATCH_SET = 'device';
const FILES = ['syx', 'plan.json', 'addrmap.json'];
/** The card of the old release: the modules and the services that they need. The package and the port file go with them. */
const CARD_DEVICES = ['dt2', 'dn2'];
const CARD_MODULES = ['digikit/debug', 'digikit/remote', 'test/dyn-fx-gain', 'test/sine', 'test/shortcut-demo'];
const CARD_SERVICES = ['fx', 'machines', 'project', 'sequencer', 'shortcuts'];
const CARD = [
  'system.dksp',
  ...CARD_MODULES.map((id) => `${id.split('/').at(-1)}.dkm`),
  ...CARD_SERVICES.map((name) => `${name}.dks`),
  'port.dkport',
];

/** The images of the record: one per device that has a record and a stock firmware at hand. */
const wanted = () => {
  const records = parse(readFileSync(join(root, 'packages/patchkit-module/src/syspkg/cores.toml'), 'utf8'));
  return CELLS.filter((cell) => records[cell.dev] && existsSync(syxPath(cell))).map((cell) => {
    const commit = records[cell.dev].oldest;
    const stock = syxPath(cell);
    const key = `${commit.slice(0, 12)}-${sha256File(stock).slice(0, 12)}`;
    return { device: cell.dev, commit, stock, store: join(root, 'out/oldest-core', key) };
  });
};

const extensions = [...FILES, ...CARD.map((name) => `card.${name}`)];
const has = (image, ext) => existsSync(join(image.store, `${image.device}.${ext}`));
const extensionsOf = (image) => (CARD_DEVICES.includes(image.device) ? extensions : FILES);
const stored = (image) => extensionsOf(image).every((ext) => has(image, ext));

const run = (command, args, cwd, env = process.env) => {
  const done = spawnSync(command, args, { cwd, env, stdio: ['ignore', 'inherit', 'inherit'] });
  if (done.status !== 0)
    throw new Error(`oldest core image: ${command} ${args.join(' ')} failed (${done.status ?? done.signal})`);
};

/** The installed packages (the glyph renderer has its own). */
const LINKED_PACKAGES = ['node_modules', 'packages/dkglyph/node_modules'];

/** Remove `file` only when it is a link: what it points at is not ours, and a folder of the tree stays. */
const unlink = (file) => {
  if (lstatSync(file, { throwIfNoEntry: false })?.isSymbolicLink()) unlinkSync(file);
};

/** A file of the store appears whole. A file that is there stays: the store is shared. */
const keep = (image, from, ext) => {
  if (has(image, ext)) return;
  const to = join(image.store, `${image.device}.${ext}`);
  mkdirSync(image.store, { recursive: true });
  copyFileSync(from, `${to}.tmp-${process.pid}`);
  renameSync(`${to}.tmp-${process.pid}`, to);
};

/** The card files of the release in `tree`, by the targets of that commit. */
const buildCard = (tree, images) => {
  const services = CARD_SERVICES.map((name) => `core/services/${name}`);
  const env = { ...process.env, NX_DAEMON: 'false', NX_PARALLEL: '2' };
  delete env.NX_WORKSPACE_ROOT_PATH;
  // nx loads the packages of the tree by name, which the links of this checkout do not give: the tree gets its own, from the pnpm store
  for (const name of LINKED_PACKAGES) unlink(join(tree, name));
  run('pnpm', ['install', '--offline', '--frozen-lockfile'], tree, env);
  const nx = (target, projects) =>
    run(
      'node_modules/.bin/nx',
      ['run-many', '-t', target, '-p', projects.join(','), '--output-style=static'],
      tree,
      env,
    );
  nx('pack', [...CARD_MODULES, ...services]);
  nx('package', ['core/runtime']);
  nx('ports', ['patchkit']);
  for (const image of images) {
    const packed = join(tree, 'dist/modules', image.device);
    for (const name of CARD) {
      let from = join(packed, name);
      if (name === 'system.dksp') from = join(tree, 'dist/syspkg/runtime/system.dksp');
      if (name === 'port.dkport') from = portFile(join(tree, 'dist/ports'), image.device);
      keep(image, from, `card.${name}`);
    }
  }
};

const portFile = (folder, device) => {
  const version = CELLS.find((cell) => cell.dev === device).ver;
  return join(folder, `${device}-${version}.dkport`);
};

/** Builds the images and cards of one commit in a throwaway worktree. */
const build = (commit, images) => {
  const scratch = mkdtempSync(join(tmpdir(), 'digi-oldest-core-'));
  const tree = join(scratch, 'tree');
  // the toolchains of this checkout, and the installed packages that the build runs
  const links = ['out', ...LINKED_PACKAGES];
  try {
    run('git', ['worktree', 'add', '--quiet', '--detach', tree, commit], root);
    for (const name of links) if (!existsSync(join(tree, name))) symlinkSync(join(root, name), join(tree, name));
    const unmade = images.filter((image) => !FILES.every((ext) => has(image, ext)));
    if (unmade.length) {
      run('node', ['tools/nx/rust-env.mjs', '--', 'cargo', 'build', '-p', 'patchkit', '--release', '--offline'], tree);
      const patchkit = join(tree, 'dist/native-target/nogen/release/patchkit');
      run(patchkit, ['--root', tree, 'build', '--tree', 'runtime'], tree);
      for (const image of unmade) {
        const out = join(scratch, image.device);
        run(
          patchkit,
          [
            '--root',
            tree,
            'apply',
            '--firmware',
            image.stock,
            '--set',
            PATCH_SET,
            '-o',
            `${out}.syx`,
            '--plan',
            `${out}.plan.json`,
            '--addrmap',
            `${out}.addrmap.json`,
          ],
          tree,
        );
        for (const ext of FILES) keep(image, `${out}.${ext}`, ext);
      }
    }
    const carded = images.filter((image) => CARD_DEVICES.includes(image.device));
    if (carded.length) buildCard(tree, carded);
  } finally {
    // the links first: what they point at is not ours
    for (const name of links) unlink(join(tree, name));
    if (existsSync(tree)) spawnSync('git', ['worktree', 'remove', '--force', tree], { cwd: root });
    rmSync(scratch, { recursive: true, force: true });
  }
};

const main = () => {
  // a stopped run still removes its worktree: the child gets the signal, spawnSync returns and `finally` runs
  for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.on(signal, () => {});
  const images = wanted();
  const missing = Map.groupBy(
    images.filter((image) => !stored(image)),
    (image) => image.commit,
  );
  for (const [commit, group] of missing) {
    console.log(`oldest core image: building ${group.map((i) => i.device).join(', ')} at ${commit.slice(0, 12)}`);
    try {
      build(commit, group);
    } catch (error) {
      throw new Error(
        `oldest core image: ${commit.slice(0, 12)} cannot be built any more (above). Either copy its stored images from a computer that has them ` +
          `(${group.map((i) => i.store).join(', ')}), or declare a newer oldest core: mise run cores:declare needs-this-core`,
        { cause: error },
      );
    }
  }
  const bytes = join(root, 'dist/bytes/oldest-core');
  rmSync(bytes, { recursive: true, force: true });
  mkdirSync(bytes, { recursive: true });
  for (const image of images)
    for (const ext of extensionsOf(image))
      copyFileSync(join(image.store, `${image.device}.${ext}`), join(bytes, `${image.device}.${ext}`));
  console.log(`oldest core image: ${images.map((i) => i.device).join(', ')} in dist/bytes/oldest-core/`);
};

main();
