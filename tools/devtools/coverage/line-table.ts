// The source lines of a module's ColdFire code (`patchkit lines`): ranges of module-relative addresses, each with a file and a line.

/** `patchkit lines` output: `files` repository-relative; a range is `[start, end, file index, line]`, sorted by start, `end` exclusive. */
export interface LinesFile {
  files: string[];
  ranges: [number, number, number, number][];
}

/** Lines by file. */
export type LineSets = Map<string, Set<number>>;

const fileAt = (table: LinesFile, index: number): string => {
  const file = table.files[index];
  if (file === undefined) throw new Error(`the lines table has no file ${index}`);
  return file;
};

const add = (sets: LineSets, file: string, line: number) => {
  let lines = sets.get(file);
  if (!lines) sets.set(file, (lines = new Set()));
  lines.add(line);
};

/** Every line that has code: the lines a hit can count against. */
export function instrumentedLines(table: LinesFile): LineSets {
  const out: LineSets = new Map();
  for (const [, , file, line] of table.ranges) add(out, fileAt(table, file), line);
  return out;
}

/** The lines with at least one instruction in `offsets` (sorted, module-relative). */
export function hitLines(table: LinesFile, offsets: readonly number[]): LineSets {
  const out: LineSets = new Map();
  let r = 0;
  for (const at of offsets) {
    let range = table.ranges[r];
    while (range && range[1] <= at) range = table.ranges[++r];
    if (range && range[0] <= at) add(out, fileAt(table, range[2]), range[3]);
  }
  return out;
}

/** How many of `offsets` (sorted, module-relative) lie in a range of the table: the instructions that got a line. */
export function placedCount(table: LinesFile, offsets: readonly number[]): number {
  let n = 0;
  let r = 0;
  for (const at of offsets) {
    while (r < table.ranges.length && table.ranges[r]![1] <= at) r++;
    if (r < table.ranges.length && table.ranges[r]![0] <= at) n++;
  }
  return n;
}

/** The file and line of the code at `offset`, or undefined where the table has none. */
export function lineAt(table: LinesFile, offset: number): { file: string; line: number } | undefined {
  let lo = 0;
  let hi = table.ranges.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if ((table.ranges[mid]?.[1] ?? Infinity) <= offset) lo = mid + 1;
    else hi = mid;
  }
  const range = table.ranges[lo];
  return range && range[0] <= offset ? { file: fileAt(table, range[2]), line: range[3] } : undefined;
}
