// The progress of a running device task, from the small file each test process rewrites (progress-<pid>.json)
// and the per-process logs (tests-<pid>.jsonl) of packages/test-support/src/test-events: "test k of n: <name>".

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

// The progress of `task` over the progress files of its processes (packages/test-support/src/test-events/progress.ts):
// the newest run that has the task. n is the sum of the file plans, k the finished tests plus one running test per
// process, `name` the test of the most recently updated process. undefined when no process wrote one.
export const mergeProgress = (files, task) => {
  const mine = files.filter((f) => f?.task === task);
  if (mine.length === 0) return undefined;
  const run = mine
    .map((f) => f.run)
    .toSorted()
    .at(-1);
  const inRun = mine.filter((f) => f.run === run);
  const k = inRun.reduce((a, f) => a + f.done + (f.open ? 1 : 0), 0);
  const n = inRun.reduce((a, f) => a + f.n, 0);
  const latest = inRun.toSorted((a, b) => a.updated - b.updated).at(-1);
  const at = latest.open ?? latest.last;
  return { run, k, n: Math.max(n, k), name: at?.name, file: at?.file, since: latest.open?.at ?? latest.last?.end };
};

const WATCH_MS = 24 * 3600_000; // launcher runs younger than this are looked at for a live task
const PROGRESS_FILE = /^progress-\d+\.json$/;
const TESTS_FILE = /^tests(-\d+)?\.jsonl$/;

const parseJson = (text) => {
  try {
    return text ? JSON.parse(text) : undefined;
  } catch {
    return undefined;
  }
};

// The progress of `task` in `lane`'s launcher runs of the last day (out/runs/nx/<stamp>/progress-<pid>.json, one small
// file per test process, rewritten in place).
export const readProgress = ({ io, lane, task, now = Date.now() }) => {
  if (!lane) return undefined;
  const base = `${lane}/out/runs/nx`;
  const files = (io.readdir(base) ?? [])
    .filter((n) => !n.endsWith('.log') && stampMs(n) >= now - WATCH_MS)
    .flatMap((d) =>
      (io.readdir(`${base}/${d}`) ?? [])
        .filter((f) => PROGRESS_FILE.test(f))
        .map((f) => parseJson(io.read(`${base}/${d}/${f}`))),
    );
  return mergeProgress(files, task);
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
  for (const d of dirs.toSorted()) {
    const logs = (io.readdir(`${base}/${d}`) ?? []).filter((f) => TESTS_FILE.test(f));
    for (const r of logs.flatMap((f) => parseRecords(io.read(`${base}/${d}/${f}`))))
      if (r.type === 'test' && r.task === task && r.end >= from && r.start <= to)
        out.push({ file: r.file, name: r.name, start: r.start, end: r.end, state: r.state, dsp: r.dsp?.used ?? false });
  }
  return out.toSorted((a, b) => a.start - b.start);
};
