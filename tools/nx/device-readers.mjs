// Who reads which table of a device file (`devices/<stem>.toml`), for the selection of an edit of it. Most tables are read by many things (the
// emulator profile, patchkit, the workbench), so an edit of them selects every device run of the device (device-owners.mjs rule 1). A few tables
// have one reader: the `[ui]` tables are read only by the device-file helpers of test-support (`viewStackFactsOf`, `viewClassOf`, the machine list
// and sound menu facts), through the parsed file's `.ui`. No Rust, Python or app code reads `ui`.
// The decision is by convention, with a safe default:
//   - a table whose root (`ui` of `ui.views`) is in READER_ROOTS has the files of that root's folder that read `file.<root>` as its readers;
//   - an edit confined to such tables is proved by its readers: they are the foundations of the device tests (foundations.mjs), so the basic device check
//     of the device stands for them, as for an edit of the helper code itself;
//   - any other table, a root with no reader found, a reader that is not a foundation (its importers would have to run), a new file or a parse error: wide.
// Pure over the texts and the reader index; the callers (gate-context.mjs, tia/shadow.ts) do the I/O.
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { changedTables } from './device-tables.mjs';

/** The root tables of a device file that only TypeScript helpers read, and the folder of those helpers. */
export const READER_ROOTS = { ui: 'packages/test-support/src' };

/** `{ <root>: [file] }`: the non-test files of each root's folder that read `file.<root>` (the parsed device file's property), repository-relative. */
export const readerIndex = (workspaceRoot, roots = READER_ROOTS) =>
  Object.fromEntries(
    Object.entries(roots).map(([root, dir]) => {
      const accessor = new RegExp(`\\bfile\\??\\.${root}\\b`);
      const files = globSync(`${dir}/**/*.ts`, { cwd: workspaceRoot })
        .filter((f) => !f.endsWith('.test.ts') && accessor.test(readFileSync(join(workspaceRoot, f), 'utf8')))
        .toSorted();
      return [root, files];
    }),
  );

/**
 * The reader files that prove an edit of the tables `tables` (dotted paths, `changedTables`), or undefined when the edit stays wide: a table whose root
 * has no entry in `index` or no reader, or a reader that `isFoundation` (given its repository-relative path) denies. An empty list of tables has no readers.
 */
export const readersOfTables = (tables, index, isFoundation = () => true) => {
  if (!tables?.length) return undefined;
  const files = new Set();
  for (const table of tables) {
    const readers = index[table.split('.')[0]];
    if (!table || !readers?.length) return undefined;
    readers.forEach((f) => files.add(f));
  }
  return [...files].every(isFoundation) ? [...files].toSorted() : undefined;
};

/** `readersOfTables` for the edit from `base` to `head` (texts of one device file). */
export const deviceFileReaders = (base, head, index, isFoundation) =>
  readersOfTables(changedTables(base, head), index, isFoundation);
