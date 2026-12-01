// The progress of a running device task, from the per-test records its reporter appends to tests.jsonl
// (packages/test-support/src/test-events): "test k of n: <name>".

const TAIL_BYTES = 256 * 1024;
const RUN_DIRS = 3; // newest launcher run dirs of a lane that are looked at

// Records of a JSON-lines text; a cut first line (a tail read) and bad lines are skipped.
export const parseRecords = (text) =>
  (text ?? '').split('\n').flatMap((line) => {
    if (!line.startsWith('{')) return [];
    try {
      return [JSON.parse(line)];
    } catch {
      return [];
    }
  });

// The progress of `task` over `records` (all of one or several runs): the newest run that has the task. n is the
// sum of the file plans of that run, k the finished tests plus the running one, `name` the last test that began
// without a result yet (else the last finished). undefined when the task has no record.
export const progressOf = (records, task) => {
  const mine = records.filter((r) => r.task === task);
  if (mine.length === 0) return undefined;
  const run = mine.at(-1).run;
  const inRun = mine.filter((r) => r.run === run);
  const plans = new Map();
  for (const r of inRun) if (r.type === 'plan') plans.set(r.file, r.total);
  const done = inRun.filter((r) => r.type === 'test');
  const finished = new Set(done.map((r) => `${r.file}\0${r.name}`));
  const open = inRun.findLast((r) => r.type === 'start' && !finished.has(`${r.file}\0${r.name}`));
  const n = [...plans.values()].reduce((a, b) => a + b, 0);
  const running = open ? 1 : 0;
  return {
    run,
    k: done.length + running,
    n: Math.max(n, done.length + running),
    name: open?.name ?? done.at(-1)?.name,
    file: open?.file ?? done.at(-1)?.file,
    since: open?.at ?? done.at(-1)?.end,
  };
};

const tail = (io, file) => io.tail?.(file, TAIL_BYTES) ?? io.read(file);

// The progress of `task` in `lane`'s newest launcher runs (out/runs/nx/<stamp>/tests.jsonl).
export const readProgress = ({ io, lane, task }) => {
  if (!lane) return undefined;
  const base = `${lane}/out/runs/nx`;
  const dirs = (io.readdir(base) ?? [])
    .filter((n) => !n.endsWith('.log'))
    .sort()
    .slice(-RUN_DIRS);
  const records = dirs.flatMap((d) => parseRecords(tail(io, `${base}/${d}/tests.jsonl`)));
  return progressOf(records, task);
};

// Start of a launcher run from its dir name (`2026-12-02T07-53-25-123Z-<pid>`), NaN for another name.
export const stampMs = (name) => {
  const m = /^(\d{4}-\d\d-\d\d)T(\d\d)-(\d\d)-(\d\d)-(\d{3})Z-\d+$/.exec(name);
  return m ? Date.parse(`${m[1]}T${m[2]}:${m[3]}:${m[4]}.${m[5]}Z`) : Number.NaN;
};

const RUN_SPAN_MS = 6 * 3600_000; // a launcher run is older than its task by at most this

// The tests recorded for `task` in `lane` that ran in [from, to]: the per-test segments of a finished task.
export const readSegments = ({ io, lane, task, from, to }) => {
  const base = `${lane}/out/runs/nx`;
  const out = [];
  const dirs = (io.readdir(base) ?? []).filter((n) => {
    const at = stampMs(n);
    return at <= to && at >= from - RUN_SPAN_MS;
  });
  for (const d of dirs.sort()) {
    for (const r of parseRecords(io.read(`${base}/${d}/tests.jsonl`)))
      if (r.type === 'test' && r.task === task && r.end >= from && r.start <= to)
        out.push({ file: r.file, name: r.name, start: r.start, end: r.end, state: r.state, dsp: r.dsp?.used ?? false });
  }
  return out.sort((a, b) => a.start - b.start);
};
