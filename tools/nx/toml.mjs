// The one reader of a TOML file under a root.
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { parse } from 'smol-toml';
import { once } from './graph-build.mjs';

export const read = (root, toml) => {
  const path = join(root, toml);
  return once(`read\0${resolve(path)}`, () => parse(readFileSync(path, 'utf8')));
};
