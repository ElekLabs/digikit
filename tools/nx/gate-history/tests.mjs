// Views over the per-test records (tests.jsonl, written by packages/test-support/src/test-events): the slowest tests,
// flaky tests and files that declare sharc but never used the DSP. Reports, never gate failures.
import { readFileSync, readdirSync, realpathSync } from 'node:fs';
import { join } from 'node:path';

const median = (values) => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];
const keyOf = (r) => `${r.file}\0${r.name}`;
const group = (records, keyFn) => {
  const by = new Map();
  for (const r of records) by.set(keyFn(r), [...(by.get(keyFn(r)) ?? []), r]);
  return by;
};

// Test records (type 'test') of JSON-lines `texts`; torn lines and other record types are dropped.
export const parseTestRecords = (texts) =>
  texts.flatMap((text) =>
    text.split('\n').flatMap((line) => {
      if (!line.startsWith('{')) return [];
      try {
        const r = JSON.parse(line);
        return r.type === 'test' || (r.type === undefined && r.name) ? [r] : [];
      } catch {
        return [];
      }
    }),
  );

// The slowest tests by the median duration over runs: [{ file, name, medianMs, runs }]. A cached or skipped test has no
// duration worth ranking, so only passed or failed tests count.
export const slowestTests = (records, top = 10) =>
  [
    ...group(
      records.filter((r) => r.state === 'passed' || r.state === 'failed'),
      keyOf,
    ).values(),
  ]
    .map((rs) => ({
      file: rs[0].file,
      name: rs[0].name,
      medianMs: median(rs.map((r) => r.durationMs)),
      runs: new Set(rs.map((r) => r.run)).size,
    }))
    .sort((a, b) => b.medianMs - a.medianMs)
    .slice(0, top);

// Tests that both passed and failed on the same commit, in different runs (or with a record of each): [{ file, name,
// commit, passed, failed }]. Records without a commit are never compared.
export const flakyTests = (records) =>
  [
    ...group(
      records.filter((r) => r.commit && (r.state === 'passed' || r.state === 'failed')),
      (r) => `${keyOf(r)}\0${r.commit}`,
    ).values(),
  ]
    .map((rs) => ({
      file: rs[0].file,
      name: rs[0].name,
      commit: rs[0].commit,
      passed: rs.filter((r) => r.state === 'passed').length,
      failed: rs.filter((r) => r.state === 'failed').length,
    }))
    .filter((t) => t.passed > 0 && t.failed > 0)
    .sort((a, b) => b.failed - a.failed);

// Files whose session declared sharc and whose last `lastRuns` runs show no DSP use in any test: [{ file, runs, tests }].
// Fewer than `lastRuns` runs of a file is not enough evidence.
export const unusedDsp = (records, lastRuns = 3) => {
  const out = [];
  for (const [file, rs] of group(records, (r) => r.file)) {
    if (!rs.some((r) => r.dspMode === 'sharc')) continue;
    const runs = [...new Set(rs.toSorted((a, b) => a.start - b.start).map((r) => r.run))].slice(-lastRuns);
    if (runs.length < lastRuns) continue;
    const recent = rs.filter((r) => runs.includes(r.run));
    if (recent.every((r) => !r.dsp?.used)) out.push({ file, runs: runs.length, tests: recent.length });
  }
  return out.sort((a, b) => b.tests - a.tests);
};

export const testsReport = (records, { top = 10, lastRuns = 3 } = {}) => {
  const lines = [`slowest tests by median over runs (${records.length} records)`];
  for (const t of slowestTests(records, top))
    lines.push(`  ${(t.medianMs / 1000).toFixed(1).padStart(8)} s  x${t.runs}  ${t.file}  ${t.name}`);
  const flaky = flakyTests(records);
  lines.push(`flaky: passed and failed on the same commit (${flaky.length})`);
  for (const t of flaky.slice(0, top))
    lines.push(`  ${t.passed} ok ${t.failed} fail  ${t.commit}  ${t.file}  ${t.name}`);
  const unused = unusedDsp(records, lastRuns);
  lines.push(`declared sharc, no DSP use in the last ${lastRuns} runs (${unused.length})`);
  for (const f of unused.slice(0, top)) lines.push(`  ${f.tests} tests  ${f.file}`);
  return lines.join('\n');
};

// Every tests.jsonl of the worktrees' out/ (a shared out/ is read once) newer than `since`.
export const readTestFiles = (worktrees, since, fs = { readdirSync, readFileSync, realpathSync }) => {
  const seen = new Set();
  const texts = [];
  const read = (file) => {
    try {
      texts.push(fs.readFileSync(file, 'utf8'));
    } catch {
      // unreadable or gone
    }
  };
  for (const wt of worktrees) {
    let out;
    try {
      out = fs.realpathSync(join(wt, 'out'));
    } catch {
      continue;
    }
    if (seen.has(out)) continue;
    seen.add(out);
    const list = (dir) => {
      try {
        return fs.readdirSync(dir);
      } catch {
        return [];
      }
    };
    for (const d of list(join(out, 'runs/nx'))) if (!d.endsWith('.log')) read(join(out, 'runs/nx', d, 'tests.jsonl'));
    for (const f of list(join(out, 'test-events'))) if (/\.jsonl(\.1)?$/.test(f)) read(join(out, 'test-events', f));
  }
  return parseTestRecords(texts).filter((r) => r.end >= since);
};
