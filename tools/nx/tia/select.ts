// The TIA decision (docs/plans/test-impact-analysis.md): which device runs of a selection a change can reach, judged from the coverage map.
// Pure: every effect (reading hashes, git ancestry) is passed in, so host tests run it over fakes. It only narrows what the project
// selection picked; what it cannot judge it keeps, with the reason.
//
// What the map cannot vouch for contributes exactly what the project selection picked for that file; mapped files narrow; the union is the set.
// A device run `project:test-device--<stem>--<dev>` is judged by the map entries of that test file and device (`<stem> <name>`):
//   keep  basic check, a select-wide file it was selected for, no map, an `incomplete` or stale entry, the Syntakt, a change to a file the map does not know
//         that the selection picked it for, a selection reason with no file;
//   reach a file of one of its entries changed since the map (hash differs), with the old-side lines the change touches;
//   skip  none of these: the map shows the test cannot reach what changed.

import type { FileChange, Hunk } from './diff-parse.ts';
import type { CoverageMapEntry } from './map-files.ts';

export const TARGET = /^([^:]+):test-device--(.+)--(dn2|dt2|st)$/;

/** `{ project, stem, device }` of a device run id, or undefined (a generic `test-device--dn2` name has no test file to judge by). */
export const parseTarget = (id: string): { project: string; stem: string; device: string } | undefined => {
  const m = TARGET.exec(id);
  return m ? { project: m[1] as string, stem: m[2] as string, device: m[3] as string } : undefined;
};

const SIDECAR = /^(.*)\/build\/[^/]+\.dko\.prov\.json$/;

/**
 * A rebuilt committed object (its sidecar `<module>/build/x.dko.prov.json`, which holds only the hash of the sources) is the effect of the source
 * changes beside it, not a change of its own: the map attributes the code to those source lines. A sidecar that changes with no source of its module
 * in the diff (a toolchain or dependency rebuild) stays a change of its own. Returns the changes with the explained sidecars marked `derived`.
 */
export const markDerived = (changes: FileChange[]): FileChange[] =>
  changes.map((c) => {
    const dir = SIDECAR.exec(c.path)?.[1];
    if (dir === undefined) return c;
    const from = changes.filter((o) => o !== c && !SIDECAR.test(o.path) && o.path.startsWith(`${dir}/`) && !o.typeOnly);
    return from.length ? { ...c, derived: from.map((o) => o.path) } : c;
  });

const entryKey = (device: string, stem: string) => `${device}/${stem}`;
const MAX_LINES = 6;

/** A device run the project selection picked, with the reasons (`rule`, and the `file` it fired for). */
export interface SelectedRun {
  id: string;
  why?: { rule: string; file?: string }[];
}

/** A reason a device run is kept or added: `kind` says which; the other fields depend on it (see tia-explain.ts). */
export interface Reason {
  kind: string;
  file?: string;
  class?: string;
  rule?: string;
  status?: string;
  test?: string;
  modules?: string[];
  lineLevel?: boolean;
  lines?: number[];
}

export interface DecideInput {
  /** the device runs the project selection runs, with their reasons */
  selected: SelectedRun[];
  /** every device run of the repository: the ones outside `selected` that the map reaches are `add` */
  universe?: string[];
  /** ids of the basic device check */
  basic?: string[];
  entries: CoverageMapEntry[];
  /** base..head */
  changes: FileChange[];
  /** sha256 of the file at head, undefined when absent */
  hashAt: (file: string) => string | undefined;
  /** is the entry's commit an ancestor of head */
  isAncestor: (commit: string) => boolean;
  /** the select-wide class of a path */
  wideClass: (file: string | undefined) => string | undefined;
  hitLines: (lines: number[], hunks: Hunk[]) => number[];
}

export interface Decision {
  wide: { file: string; class: string }[];
  runs: { id: string; keep: boolean; reasons: Reason[] }[];
  skip: string[];
  keep: string[];
  add: { id: string; reasons: Reason[] }[];
  lineSkip: string[];
}

export const decide = ({
  selected,
  universe = [],
  basic = [],
  entries,
  changes,
  hashAt,
  isAncestor,
  wideClass,
  hitLines,
}: DecideInput): Decision => {
  const marked = markDerived(changes);
  const effective = marked.filter((c) => !c.typeOnly && !c.derived);
  const byPath = new Map<string, FileChange>();
  for (const c of marked) {
    byPath.set(c.path, c);
    if (c.oldPath) byPath.set(c.oldPath, c);
  }
  const wide = effective
    .map((c) => ({ file: c.path, class: wideClass(c.path) ?? wideClass(c.oldPath) }))
    .filter((w): w is { file: string; class: string } => w.class !== undefined);
  const mapped = new Set(entries.flatMap((e) => Object.keys(e.files)));
  const tests = new Map<string, CoverageMapEntry[]>();
  for (const e of entries) {
    const key = entryKey(e.device, e.test.split(' ')[0] as string);
    tests.set(key, [...(tests.get(key) ?? []), e]);
  }
  const basicIds = new Set(basic);

  // What the map says about one device run: reasons to run it, or why the map cannot say.
  const reach = (id: string): { keep: Reason[]; reach: Reason[] } => {
    const t = parseTarget(id);
    if (!t) return { keep: [{ kind: 'no-test-file' }], reach: [] };
    if (t.device === 'st') return { keep: [{ kind: 'st-unverified' }], reach: [] };
    const own = tests.get(entryKey(t.device, t.stem));
    if (!own) return { keep: [{ kind: 'no-map' }], reach: [] };
    const keep: Reason[] = [];
    const found = new Map<string, Reason>();
    for (const e of own) {
      if (e.incomplete?.length) keep.push({ kind: 'incomplete', test: e.test, modules: e.incomplete });
      if (!isAncestor(e.commit)) keep.push({ kind: 'stale-commit', test: e.test });
      for (const [file, { sha256, lines }] of Object.entries(e.files)) {
        if (hashAt(file) === sha256) continue;
        const change = byPath.get(file);
        if (change?.typeOnly || change?.derived) continue;
        const key = `${change ? 'changed' : 'stale'} ${file}`;
        if (found.has(key)) continue;
        if (!change) {
          found.set(key, { kind: 'stale', file, test: e.test });
          continue;
        }
        const hit = change.hunks && change.path === file ? hitLines(lines, change.hunks) : undefined;
        found.set(key, {
          kind: 'changed',
          file,
          status: change.status,
          test: e.test,
          lineLevel: hit === undefined ? undefined : hit.length > 0,
          lines: hit?.slice(0, MAX_LINES),
        });
      }
    }
    return { keep, reach: [...found.values()] };
  };

  const judged = selected.map(({ id, why = [] }): Decision['runs'][number] => {
    if (basicIds.has(id) || why.some((w) => w.rule === 'basic-check'))
      return { id, keep: true, reasons: [{ kind: 'basic-check' }] };
    const got = reach(id);
    const reasons = [...got.keep, ...got.reach];
    for (const w of why) {
      if (!w.file) {
        reasons.push({ kind: 'selection-reason', rule: w.rule });
        continue;
      }
      const c = byPath.get(w.file);
      const wideFile = wide.find((x) => x.file === c?.path);
      if (wideFile) reasons.push({ kind: 'wide', ...wideFile, rule: w.rule });
      else if (c && !c.typeOnly && !c.derived && !mapped.has(c.path) && !mapped.has(c.oldPath))
        reasons.push({ kind: c.status === 'A' ? 'new-file' : 'unmapped', file: w.file, rule: w.rule });
    }
    return { id, keep: reasons.length > 0, reasons };
  });

  const chosen = new Set(selected.map((s) => s.id));
  const add = universe
    .filter((id) => !chosen.has(id) && parseTarget(id)?.device !== 'st')
    .map((id) => ({ id, reasons: reach(id).reach }))
    .filter((a) => a.reasons.length);

  // The line-level view, for the shadow comparison: a kept run stays under line level unless every reason is a changed file whose
  // touched lines the test never ran.
  const lineSkip = judged
    .filter((j) => j.keep && j.reasons.every((r) => r.kind === 'changed' && r.lineLevel === false))
    .map((j) => j.id);
  return {
    wide,
    runs: judged,
    skip: judged.filter((j) => !j.keep).map((j) => j.id),
    keep: judged.filter((j) => j.keep).map((j) => j.id),
    add,
    lineSkip,
  };
};
