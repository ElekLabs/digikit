import { existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

// The repository root: the files a record declares resolve against it, whatever the working directory.
const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');

export const DRIVER_ROOTS = ['packages/dk-session/', 'packages/test-support/', 'packages/control-client/'];

// The driver files the records declare as the subject of their tests (`driverSubjects`, files relative to the workspace). A test that
// exists to test a driver file (the USB bulk client) keeps it in its merge and narrow keys, reached by an import or not; a global
// DRIVER_SUBJECT_FILES entry holds for every test. The one reader: the keys, the merge-gate selection (device-owners.mjs), the stock
// inputs and the read audit all take the declaration from here. Files resolve against the repository root. Throws on a malformed list, a path outside DRIVER_ROOTS or a file that is missing.
export const driverSubjectsOf = (recs, base = ROOT) => [
  ...new Set(
    recs.flatMap((rec) => {
      const list = rec.driverSubjects ?? [];
      const at = `driverSubjects of the record of ${(rec.files ?? []).join(', ')}`;
      if (!Array.isArray(list) || list.some((f) => typeof f !== 'string'))
        throw new Error(`${at} must be a list of file paths`);
      for (const f of list) {
        if (!DRIVER_ROOTS.some((root) => f.startsWith(root)))
          throw new Error(`${at}: ${f} is not under a driver root (${DRIVER_ROOTS.join(', ')})`);
        if (!existsSync(join(base, f))) throw new Error(`${at}: ${f} does not exist`);
      }
      return list;
    }),
  ),
];
