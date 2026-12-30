// The fan-out decision (docs/TESTING.md "Fan-out report"): for each source file, how many device runs a change to it selects, answered two ways,
// then weighted by how often the file changes. Pure: the Nx explain, the coverage map entries and the git log come in as data, so host tests run it
// over fakes.
//   Nx fan-out        the device runs Nx reaches from the file alone, by the cut of explain.mjs `reachedTasks` (the gate's own walk): import- and
//                     project-graph driven, with the device cache keys. The ownership and area rules of device-selection.mjs are not in it.
//   executed fan-out  the device runs (device + test file) whose coverage map entry shows a line of the file executed.
// @ts-expect-error explain.mjs is untyped JavaScript
import { reachedTasks as reachedTasksUntyped } from '../explain.mjs';
import type { CoverageMapEntry } from './map-files.ts';

/** One reason of the Nx explain (explain.mjs `reasonsOf`): `kind`, and the `file` or `producer` it names. */
export interface Reason {
  kind: string;
  file?: string;
  producer?: string;
  [field: string]: unknown;
}
export interface ProjectNode {
  name: string;
  root: string;
  config: unknown;
}
type ReachedTasks = (
  reasons: Map<string, Reason[]>,
  projects: ProjectNode[],
  cut: {
    differs: Set<string>;
    ignored: Set<string>;
    configChange: (file: string) => { all: boolean; metadataOnly: boolean };
  },
) => Set<string>;
const reachedTasks = reachedTasksUntyped as ReachedTasks;

export const DEVICE_RUN = /^[^:]+:test-device--(.+)--(dn2|dt2|st)$/;

/**
 * The device runs Nx reaches from each file alone.
 * @param {Map<string, object[]>} reasons task id -> reasons (explain.mjs `reasonsOf`), read against a base that makes every file changed
 * @param {object[]} projects the Nx graph nodes (`name`, `root`, `config`)
 * @param {string[]} files the files to answer for
 * @returns {Map<string, string[]>} file -> device run ids
 */
export const nxFanOut = (
  reasons: Map<string, Reason[]>,
  projects: ProjectNode[],
  files: string[],
): Map<string, string[]> => {
  const deviceRuns = [...reasons.keys()].filter((id) => DEVICE_RUN.test(id));
  const structural = new Map<string, Reason[]>();
  const byFile = new Map<string, Map<string, Reason[]>>();
  for (const [id, rs] of reasons) {
    structural.set(
      id,
      rs.filter((r) => r.kind === 'dependent-output'),
    );
    for (const r of rs) {
      if (r.kind === 'dependent-output' || !r.file) continue;
      const tasks = byFile.get(r.file) ?? new Map<string, Reason[]>();
      byFile.set(r.file, tasks);
      tasks.set(id, [...(tasks.get(id) ?? []), r]);
    }
  }
  const memo = new Map<string, string[]>();
  const configChange = () => ({ all: true, metadataOnly: false });
  const reachedBy = (tasks: Map<string, Reason[]>): string[] => {
    const key = [...tasks.keys()].toSorted().join('|');
    if (!memo.has(key)) {
      const own = new Map([...structural].map(([id, rs]) => [id, [...rs, ...(tasks.get(id) ?? [])]]));
      const reached = reachedTasks(own, projects, { differs: new Set(), ignored: new Set(), configChange });
      memo.set(
        key,
        deviceRuns.filter((id) => reached.has(id)),
      );
    }
    return memo.get(key) ?? [];
  };
  return new Map(
    files.map((f) => {
      const tasks = byFile.get(f);
      return [f, tasks ? reachedBy(tasks) : []];
    }),
  );
};

/** `device/stem` of a map entry (its `test` is `<stem> <name>`: the key decide() of select.mjs uses). */
export const runOfEntry = (e: Pick<CoverageMapEntry, 'device' | 'test'>): string =>
  `${e.device}/${e.test.split(' ')[0]}`;

/** file -> the device runs whose entries show a line of it executed, and the set of device runs the map knows. */
export const executedFanOut = (
  entries: CoverageMapEntry[],
): { byFile: Map<string, Set<string>>; runs: Set<string> } => {
  const byFile = new Map<string, Set<string>>();
  const runs = new Set<string>();
  for (const e of entries) {
    const run = runOfEntry(e);
    runs.add(run);
    for (const [file, entry] of Object.entries(e.files)) {
      // A hand-edited or older map file may lack `lines`: no lines.
      const lines = (entry as { lines?: number[] }).lines ?? [];
      if (lines.length === 0) continue;
      if (!byFile.has(file)) byFile.set(file, new Set());
      byFile.get(file)?.add(run);
    }
  }
  return { byFile, runs };
};

const GUEST_EXT = /\.(rs|c|h)$/;
const area = (file: string): string => file.split('/').slice(0, 2).join('/');

/**
 * Whether the map can say anything about a file: guest code (`.rs .c .h`) in a two-level directory where some file is in the map. A file anywhere
 * else (TypeScript, Python, host crates, data) is outside the map: its executed fan-out is unknown, not zero.
 */
export const attributable = (file: string, mappedAreas: Set<string>): boolean =>
  GUEST_EXT.test(file) && mappedAreas.has(area(file));

export const mappedAreas = (mappedFiles: Iterable<string>): Set<string> => new Set([...mappedFiles].map(area));

/** file -> commits touching it, from `git log --name-only --pretty=format:` output (blank lines separate commits). */
export const parseChurn = (text: string): Map<string, number> => {
  const counts = new Map<string, number>();
  for (const line of text.split('\n')) if (line) counts.set(line, (counts.get(line) ?? 0) + 1);
  return counts;
};

export interface Thresholds {
  high: number;
  low: number;
  hotChurn: number;
}
export const THRESHOLDS: Thresholds = { high: 0.25, low: 0.05, hotChurn: 8 };

/**
 * The class of a file. `nx`, `exec`: shares of the device runs the file reaches (exec is undefined when the map cannot attribute the file).
 *   over-coupled   Nx reaches many, the map shows few ran its lines: the selection is wider than the code
 *   central-hot    many runs execute it and it changes often: the real cost
 *   central-cold   many runs execute it, it rarely changes
 *   unattributed   Nx reaches many, the map cannot judge the file
 *   fine           the rest
 */
export const classify = (
  { nx, exec, churn90 }: { nx: number; exec: number | undefined; churn90: number },
  t: Thresholds = THRESHOLDS,
): string => {
  if (exec === undefined) return nx >= t.high ? 'unattributed' : 'fine';
  if (exec >= t.high) return churn90 >= t.hotChurn ? 'central-hot' : 'central-cold';
  if (nx >= t.high && exec <= t.low) return 'over-coupled';
  return 'fine';
};

/**
 * One row per file with churn in the window, ranked by Nx fan-out times 90-day churn.
 * `existedAtMap`: the files of the commit the map was recorded at; a newer file is outside the map, not unexecuted.
 */
export interface Row {
  file: string;
  nx: number;
  exec: number | undefined;
  churn30: number;
  churn90: number;
  weight: number;
  class: string;
}
export const rows = (
  {
    files,
    nx,
    exec,
    execRuns,
    nxRuns,
    areas,
    churn30,
    churn90,
    existedAtMap,
  }: {
    files: string[];
    nx: Map<string, string[]>;
    exec: Map<string, Set<string>>;
    execRuns: number;
    nxRuns: number;
    areas: Set<string>;
    churn30: Map<string, number>;
    churn90: Map<string, number>;
    existedAtMap?: Set<string>;
  },
  t: Thresholds = THRESHOLDS,
): Row[] =>
  files
    .map((file) => {
      const nxCount = nx.get(file)?.length ?? 0;
      const known = attributable(file, areas) && (existedAtMap?.has(file) ?? true);
      const execCount = known ? (exec.get(file)?.size ?? 0) : undefined;
      const c90 = churn90.get(file) ?? 0;
      const cls = classify(
        {
          nx: nxRuns ? nxCount / nxRuns : 0,
          exec: known && execRuns ? (execCount ?? 0) / execRuns : known ? 0 : undefined,
          churn90: c90,
        },
        t,
      );
      return {
        file,
        nx: nxCount,
        exec: execCount,
        churn30: churn30.get(file) ?? 0,
        churn90: c90,
        weight: nxCount * c90,
        class: cls,
      };
    })
    .filter((r) => r.churn90 > 0)
    .toSorted((a, b) => b.weight - a.weight || b.churn90 - a.churn90 || a.file.localeCompare(b.file));

export const CLASSES = ['over-coupled', 'central-hot', 'central-cold', 'unattributed', 'fine'];

/** Per class: files, summed weight and the three heaviest. */
export const summarize = (all: Row[]) =>
  CLASSES.map((cls) => {
    const of = all.filter((r) => r.class === cls);
    return {
      class: cls,
      files: of.length,
      weight: of.reduce((s, r) => s + r.weight, 0),
      top: of.slice(0, 3).map((r) => r.file),
    };
  });

/** Churn-weighted Nx fan-out summed per project-like directory (the first two path segments): where the weight sits. */
export const byArea = (all: Row[], n = 10): [string, number][] => {
  const sums = new Map<string, number>();
  for (const r of all) sums.set(area(r.file), (sums.get(area(r.file)) ?? 0) + r.weight);
  return [...sums].toSorted((a, b) => b[1] - a[1]).slice(0, n);
};

export const table = (list: Row[]): string =>
  [
    '| # | file | Nx runs | executed runs | churn 30d | churn 90d | Nx x churn | class |',
    '| ---: | --- | ---: | ---: | ---: | ---: | ---: | --- |',
    ...list.map(
      (r, i) =>
        `| ${i + 1} | \`${r.file}\` | ${r.nx} | ${r.exec ?? 'n/a'} | ${r.churn30} | ${r.churn90} | ${r.weight} | ${r.class} |`,
    ),
  ].join('\n');
