// A BlobStore in a folder, one file per key, for a command line. A file is replaced whole: a stop leaves the old value or the new one.
import { mkdir, readFile, rename, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import type { BlobStore } from '../blob-store.ts';

export function fileBlobStore(folder: string): BlobStore {
  const file = (key: string) => path.join(folder, encodeURIComponent(key));
  return {
    async get(key) {
      try {
        return new Uint8Array(await readFile(file(key)));
      } catch (e) {
        if ((e as NodeJS.ErrnoException).code === 'ENOENT') return undefined;
        throw e;
      }
    },
    async put(key, value) {
      await mkdir(folder, { recursive: true });
      const part = `${file(key)}.part-${process.pid}`;
      await writeFile(part, value);
      await rename(part, file(key));
    },
    delete: (key) => rm(file(key), { force: true }),
  };
}
