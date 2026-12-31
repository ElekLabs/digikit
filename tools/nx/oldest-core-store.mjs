// The store of the oldest core images and cards (out/oldest-core/, one folder per commit and stock image), and how their build runs.
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, lstatSync, mkdirSync, renameSync, unlinkSync } from 'node:fs';
import { join } from 'node:path';

export const run = (command, args, cwd, env = process.env) => {
  const done = spawnSync(command, args, { cwd, env, stdio: ['ignore', 'inherit', 'inherit'] });
  if (done.status !== 0)
    throw new Error(`oldest core image: ${command} ${args.join(' ')} failed (${done.status ?? done.signal})`);
};

/** The installed packages (the glyph renderer has its own). */
export const LINKED_PACKAGES = ['node_modules', 'packages/dkglyph/node_modules'];

/** Remove `file` only when it is a link: what it points at is not ours, and a folder of the tree stays. */
export const unlink = (file) => {
  if (lstatSync(file, { throwIfNoEntry: false })?.isSymbolicLink()) unlinkSync(file);
};

export const has = (image, ext) => existsSync(join(image.store, `${image.device}.${ext}`));

/** A file of the store appears whole. A file that is there stays: the store is shared. */
export const keep = (image, from, ext) => {
  if (has(image, ext)) return;
  const to = join(image.store, `${image.device}.${ext}`);
  mkdirSync(image.store, { recursive: true });
  copyFileSync(from, `${to}.tmp-${process.pid}`);
  renameSync(`${to}.tmp-${process.pid}`, to);
};
