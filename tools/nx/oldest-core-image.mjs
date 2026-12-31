// The oldest core image (docs/DEVELOPMENT.md "The oldest core image"): the stock firmware with the core that the commit `oldest` of the record
// `[DEVICE]` in packages/patchkit-module/src/syspkg/cores.toml flashed, the oldest core that today's system package is declared to run on. This file is its one
// owner and recipe.
//
// With each image goes the card of that release (oldest-core-card.mjs), as flat files `<device>.card.<name>`: an update from that release is
// tested over them.
//   node tools/nx/oldest-core-image.mjs    each image: from the store out/oldest-core/, built there first when missing, copied to
//                                          dist/bytes/oldest-core/
// The store of images and cards is oldest-core-store.mjs.
// The inputs of an image are the commit and the stock image's hash. The build runs in a worktree that only this recipe makes and removes. A
// device with a record and an acceptance stock firmware that cannot be built fails.
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { CELLS, syxPath } from './device-inputs.mjs';
import { sha256File } from './digest.mjs';
import { buildCard, CARD_EXTENSIONS, hasCard } from './oldest-core-card.mjs';
import { has, keep, LINKED_PACKAGES, run, unlink } from './oldest-core-store.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
/** The patch set that the Firmware page flashes. */
const PATCH_SET = 'device';
const FILES = ['syx', 'plan.json', 'addrmap.json'];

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

const extensionsOf = (image) => (hasCard(image) ? [...FILES, ...CARD_EXTENSIONS] : FILES);
const stored = (image) => extensionsOf(image).every((ext) => has(image, ext));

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
    const carded = images.filter(hasCard);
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
