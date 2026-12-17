// What the per-case line coverage says about the tests (a candidate signal, not proof): which lines only one device test reaches, and which lines a
// device test shares with a lower level; the audit as Markdown and as an HTML page that sits beside the genhtml report.
import type { LineSets } from './line-table.ts';

/** A line as `file:line`. */
export type LineKey = string;

export interface AuditCase {
  device: string;
  file: string;
  test: string;
  /** `start_used` of the case (see `TestAudit`). */
  startUsed: string;
  /** The guest lines the case ran. */
  lines: LineSets;
}

export interface AuditOptions {
  /** Test files (by name) whose lines also count as baseline: the boot and smoke tests. The lines every case of a device ran are baseline anyway. */
  baselineFiles?: RegExp;
  /** A test with this many unique lines or fewer is a candidate to merge or drop. */
  minUnique: number;
  /** The lines each lower level (`unit`, `integration`) covered, repository-relative. */
  lower: Map<string, LineSets>;
}

export interface TestAudit {
  device: string;
  file: string;
  test: string;
  lines: number;
  /** Lines beyond the baseline. */
  beyondBaseline: number;
  /** Lines beyond the baseline that no other test of the device ran. */
  unique: number;
  /** Lines beyond the baseline that a lower level covers too. */
  lowerCovered: number;
  /** `start_used` of the case: a cold run also records boot and init, a restored one does not. */
  startUsed: string;
  flags: ('merge-or-drop' | 'move-down')[];
}

export interface FileOverlap {
  file: string;
  device: number;
  /** Per lower level: the lines of this file both it and the device ran. */
  both: Record<string, number>;
}

export interface Audit {
  options: { minUnique: number; baselineFiles?: string };
  /** Lines in the baseline, per device. */
  baseline: Record<string, number>;
  tests: TestAudit[];
  overlap: FileOverlap[];
}

const keys = (sets: LineSets): Set<LineKey> => {
  const out = new Set<LineKey>();
  for (const [file, lines] of sets) for (const line of lines) out.add(`${file}:${line}`);
  return out;
};

export function audit(cases: AuditCase[], options: AuditOptions): Audit {
  const lower = new Map([...options.lower].map(([level, sets]) => [level, keys(sets)]));
  const anyLower = new Set([...lower.values()].flatMap((s) => [...s]));
  const tests: TestAudit[] = [];
  const baseline: Record<string, number> = {};
  const deviceFiles = new Map<string, Set<LineKey>>();
  for (const device of new Set(cases.map((c) => c.device))) {
    const mine = cases.filter((c) => c.device === device).map((c) => ({ c, set: keys(c.lines) }));
    const base = new Set<LineKey>();
    if (mine.length > 1) for (const k of mine[0]?.set ?? []) if (mine.every((m) => m.set.has(k))) base.add(k);
    for (const m of mine) if (options.baselineFiles?.test(m.c.file)) for (const k of m.set) base.add(k);
    baseline[device] = base.size;
    const owners = new Map<LineKey, number>();
    for (const m of mine) for (const k of m.set) if (!base.has(k)) owners.set(k, (owners.get(k) ?? 0) + 1);
    deviceFiles.set(device, new Set(mine.flatMap((m) => [...m.set])));
    for (const { c, set } of mine) {
      const beyond = [...set].filter((k) => !base.has(k));
      const unique = beyond.filter((k) => owners.get(k) === 1).length;
      const lowerCovered = beyond.filter((k) => anyLower.has(k)).length;
      const flags: TestAudit['flags'] = [];
      if (mine.length > 1 && unique <= options.minUnique) flags.push('merge-or-drop');
      if (beyond.length > 0 && lowerCovered === beyond.length) flags.push('move-down');
      tests.push({
        device,
        file: c.file,
        test: c.test,
        lines: set.size,
        beyondBaseline: beyond.length,
        unique,
        lowerCovered,
        startUsed: c.startUsed,
        flags,
      });
    }
  }
  const everyDevice = new Set([...deviceFiles.values()].flatMap((s) => [...s]));
  const perFile = new Map<string, FileOverlap>();
  for (const k of everyDevice) {
    const file = k.slice(0, k.lastIndexOf(':'));
    const row = perFile.get(file) ?? perFile.set(file, { file, device: 0, both: {} }).get(file)!;
    row.device++;
    for (const [level, set] of lower) if (set.has(k)) row.both[level] = (row.both[level] ?? 0) + 1;
  }
  const overlap = [...perFile.values()]
    .filter((r) => Object.keys(r.both).length > 0)
    .toSorted(
      (a, b) => Object.values(b.both).reduce((n, v) => n + v, 0) - Object.values(a.both).reduce((n, v) => n + v, 0),
    );
  return {
    options: { minUnique: options.minUnique, baselineFiles: options.baselineFiles?.source },
    baseline,
    tests: tests.toSorted(
      (a, b) => a.unique - b.unique || a.file.localeCompare(b.file) || a.test.localeCompare(b.test),
    ),
    overlap,
  };
}

const NOTE =
  'Coverage is a candidate signal, not proof: a line a test does not reach may still be asserted through state, and a shared line may be asserted differently. Read each flagged test before merging, moving or dropping it.';

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

export function auditMarkdown(a: Audit, top = 30): string {
  const out = ['## Audit', '', NOTE, ''];
  out.push(
    `Baseline (lines every case of a device ran${a.options.baselineFiles ? `, plus the cases of ${a.options.baselineFiles}` : ''}): ${Object.entries(
      a.baseline,
    )
      .map(([d, n]) => `${d} ${n}`)
      .join(
        ', ',
      )} lines. Unique: lines beyond the baseline that no other test of the device ran; merge or drop at ${a.options.minUnique} or fewer.`,
    '',
    '| device | file | test | start | lines | beyond baseline | unique | lower level too | flags |',
    '| --- | --- | --- | --- | ---: | ---: | ---: | ---: | --- |',
  );
  for (const t of a.tests.slice(0, top))
    out.push(
      `| ${t.device} | ${t.file} | ${t.test} | ${t.startUsed} | ${t.lines} | ${t.beyondBaseline} | ${t.unique} | ${t.lowerCovered} | ${t.flags.join(', ')} |`,
    );
  if (a.tests.length > top) out.push('', `${a.tests.length - top} more tests in the JSON.`);
  out.push(
    '',
    '### Lines both a device test and a lower level cover',
    '',
    '| file | device lines | both |',
    '| --- | ---: | --- |',
  );
  for (const o of a.overlap.slice(0, top))
    out.push(
      `| ${o.file} | ${o.device} | ${Object.entries(o.both)
        .map(([l, n]) => `${l} ${n}`)
        .join(', ')} |`,
    );
  return `${out.join('\n')}\n`;
}

export function auditHtml(a: Audit): string {
  const rows = a.tests
    .map(
      (t) =>
        `<tr class="${t.flags.join(' ')}"><td>${esc(t.device)}</td><td>${esc(t.file)}</td><td>${esc(t.test)}</td><td>${esc(t.startUsed)}</td><td>${t.lines}</td><td>${t.beyondBaseline}</td><td>${t.unique}</td><td>${t.lowerCovered}</td><td>${t.flags.join(', ')}</td></tr>`,
    )
    .join('\n');
  const overlap = a.overlap
    .map(
      (o) =>
        `<tr><td>${esc(o.file)}</td><td>${o.device}</td><td>${Object.entries(o.both)
          .map(([l, n]) => `${esc(l)} ${n}`)
          .join(', ')}</td></tr>`,
    )
    .join('\n');
  return `<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>Test audit</title>
<style>body{font:14px system-ui,sans-serif;margin:2em}table{border-collapse:collapse}td,th{border:1px solid #ccc;padding:2px 8px}td:nth-child(n+4){text-align:right}tr.merge-or-drop{background:#fff4d6}tr.move-down{background:#e3f0ff}</style></head><body>
<p><a href="index.html">coverage report</a></p>
<h1>Test audit</h1>
<p>${esc(NOTE)}</p>
<p>Baseline: ${Object.entries(a.baseline)
    .map(([d, n]) => `${esc(d)} ${n} lines`)
    .join(
      ', ',
    )}. Unique: lines beyond the baseline that no other test of the device ran; merge or drop at ${a.options.minUnique} or fewer.</p>
<table><tr><th>device</th><th>file</th><th>test</th><th>lines</th><th>beyond baseline</th><th>unique</th><th>lower level too</th><th>flags</th></tr>
${rows}
</table>
<h2>Lines both a device test and a lower level cover</h2>
<table><tr><th>file</th><th>device lines</th><th>both</th></tr>
${overlap}
</table></body></html>
`;
}
