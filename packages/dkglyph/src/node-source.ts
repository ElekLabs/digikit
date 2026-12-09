import { readdirSync, readFileSync, statSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import type { FileSource } from './source.ts';

/** The files of a folder on disk. */
export const nodeSource: FileSource = {
  text(file) {
    try {
      return readFileSync(file, 'utf8');
    } catch (e) {
      if ((e as NodeJS.ErrnoException).code === 'ENOENT') return undefined;
      throw e;
    }
  },
  entries(dir) {
    try {
      return readdirSync(dir, { withFileTypes: true }).map((e) => ({ name: e.name, isDirectory: e.isDirectory() }));
    } catch {
      return undefined;
    }
  },
  // The query only refreshes this file; helpers it imports stay cached, so they are fresh only in a new process.
  load: (file) => import(`${pathToFileURL(file).href}?v=${statSync(file).mtimeMs}`),
};
