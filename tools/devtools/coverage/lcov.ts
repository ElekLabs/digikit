// The lcov tracefile format (`TN:`, `SF:`, `FN:`, `FNDA:`, `DA:`, `end_of_record`), read and written.

export interface FileCoverage {
  /** line -> times hit */
  lines: Map<number, number>;
  /** function name -> first line and times hit */
  functions: Map<string, { line: number; count: number }>;
}

/** Coverage by repository-relative source file. */
export type Coverage = Map<string, FileCoverage>;

export const fileCoverage = (coverage: Coverage, file: string): FileCoverage =>
  coverage.get(file) ?? coverage.set(file, { lines: new Map(), functions: new Map() }).get(file)!;

/** One test name's records, sorted by file; a function with a name that has a comma is written with the comma as `;` (the format splits on it). */
export function writeLcov(testName: string, coverage: Coverage): string {
  const out: string[] = [];
  for (const file of [...coverage.keys()].toSorted()) {
    const { lines, functions } = coverage.get(file)!;
    const fns = [...functions].map(([name, f]) => ({ ...f, name: name.replaceAll(',', ';') }));
    out.push(`TN:${testName}`, `SF:${file}`);
    for (const f of fns) out.push(`FN:${f.line},${f.name}`);
    for (const f of fns) out.push(`FNDA:${f.count},${f.name}`);
    out.push(`FNF:${fns.length}`, `FNH:${fns.filter((f) => f.count > 0).length}`);
    const rows = [...lines].toSorted((a, b) => a[0] - b[0]);
    for (const [line, count] of rows) out.push(`DA:${line},${count}`);
    out.push(`LF:${rows.length}`, `LH:${rows.filter(([, c]) => c > 0).length}`, 'end_of_record');
  }
  return out.length ? `${out.join('\n')}\n` : '';
}

/**
 * Read a tracefile. `relative` turns a source path into a repository-relative one, or undefined for a file that is not ours (it is dropped).
 * The test names are ignored: the records of all of them merge (a line keeps the larger count).
 */
export function readLcov(text: string, relative: (path: string) => string | undefined): Coverage {
  const coverage: Coverage = new Map();
  let current: FileCoverage | undefined;
  for (const row of text.split('\n')) {
    const colon = row.indexOf(':');
    const key = colon < 0 ? row : row.slice(0, colon);
    const value = colon < 0 ? '' : row.slice(colon + 1);
    if (key === 'SF') {
      const file = relative(value);
      current = file === undefined ? undefined : fileCoverage(coverage, file);
    } else if (!current) continue;
    else if (key === 'DA') {
      const [line, count] = value.split(',').map(Number);
      if (line === undefined || count === undefined) continue;
      current.lines.set(line, Math.max(current.lines.get(line) ?? 0, count));
    } else if (key === 'FN') {
      const at = value.indexOf(',');
      const name = value.slice(at + 1);
      current.functions.set(name, { line: Number(value.slice(0, at)), count: current.functions.get(name)?.count ?? 0 });
    } else if (key === 'FNDA') {
      const at = value.indexOf(',');
      const name = value.slice(at + 1);
      const fn = current.functions.get(name);
      if (fn) fn.count = Math.max(fn.count, Number(value.slice(0, at)));
    }
  }
  return coverage;
}

/** The tracefiles of one lower level read and merged: a line keeps its largest count, a function its last record. */
export function mergeLcov(texts: string[], relative: (path: string) => string | undefined): Coverage {
  const merged: Coverage = new Map();
  for (const text of texts)
    for (const [file, c] of readLcov(text, relative)) {
      const into = fileCoverage(merged, file);
      for (const [line, n] of c.lines) into.lines.set(line, Math.max(into.lines.get(line) ?? 0, n));
      for (const [name, f] of c.functions) into.functions.set(name, f);
    }
  return merged;
}
