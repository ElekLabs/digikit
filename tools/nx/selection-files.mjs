import { readFileSync } from 'node:fs';
import { posix } from 'node:path';
// The gate's own selection files: the code and data that decide which device tests a change selects (docs/TESTING.md "Runtime areas").
// `device-test-keys.mjs` is not one: it defines the device test cache keys, so its changes select normally.
// No device run proves them; the selector unit tests (`workspace:test-host`, nx-selection) and a `mise run test:plan` replay do. A change
// confined to these files selects no device test and no smoke, and a test newly named in an area entry is not "changed" by that entry.
// This list is the one owner of the set; test-subset.mjs asks it. A file missing here over-selects (it is safe), so the list is kept by hand
// and checked (`node tools/nx/check-areas.mjs`, a `lint` input): every local file test-subset.mjs imports is listed here or in
// SHARED_HELPERS.
export const SELECTION_FILES = [
  'tools/nx/runtime-areas.json',
  'tools/nx/runtime-areas.mjs',
  'tools/nx/test-subset.mjs',
  'tools/nx/device-owners.mjs',
  'tools/nx/device-tables.mjs',
  'tools/nx/file-at-ref.mjs',
  'tools/nx/gate-context.mjs',
  'tools/nx/object-feeds.mjs',
  'tools/nx/port-entries.mjs',
  'tools/nx/port-uses.mjs',
  'tools/nx/port-uses-scan.mjs',
  'tools/nx/primary-device.mjs',
  'tools/nx/selection-files.mjs',
  'tools/nx/selection-record.mjs',
];
// Files test-subset.mjs imports that something else uses too (the key definitions, the slot scheduler, the device-file lists): an edit
// changes more than the selection, so it selects normally.
export const SHARED_HELPERS = [
  'tools/nx/device-files.mjs',
  'tools/nx/digest.mjs',
  'tools/nx/driver-subjects.mjs',
  'tools/nx/not-build-inputs.mjs',
  'tools/nx/object-hash.mjs',
  'tools/nx/project-graph.mjs',
  'tools/nx/resources.mjs',
  'tools/nx/rig-preflight.mjs',
  'tools/nx/test-source.mjs',
  'tools/nx/ts-imports.mjs',
];

/** The local files (repository-relative) that `entry` imports, directly or through other local files; `entry` included. */
export const importClosure = (entry, read = (f) => readFileSync(f, 'utf8')) => {
  const seen = new Set();
  const visit = (file) => {
    if (seen.has(file)) return;
    seen.add(file);
    for (const [, spec] of read(file).matchAll(/\bfrom\s+'(\.[^']+)'/g)) visit(posix.join(posix.dirname(file), spec));
  };
  visit(entry);
  return [...seen].sort();
};
export const SELECTION_DIRS = ['tools/nx/tests/'];

export const isSelectionFile = (file) =>
  SELECTION_FILES.includes(file) || SELECTION_DIRS.some((dir) => file.startsWith(dir));

// Documentation: no device runs it, and no device or conformance test has it in its Nx inputs, so it selects no test and no smoke.
// `AGENTS.md` is the root instruction file, documentation by the same rule; READMEs and skills keep the ordinary rule.
export const isDocumentationFile = (file) => file.startsWith('docs/') || file === 'AGENTS.md';

/** Whether a non-empty change touches nothing but selection files and documentation. */
export const confinedToSelection = (changed) =>
  changed.length > 0 && changed.every((f) => isSelectionFile(f) || isDocumentationFile(f));

/**
 * The selection after the confinement rule: a diff confined to selection files drops the tests the areas and ownership chose and the
 * device files (and, in smokeSelected, the smoke set); tests the user named (`named`) always join. Pure: no I/O.
 * `selection.tests` are the automatic tests, `named` the user's; the result's `tests` is their union by project and file.
 */
export const applyConfinement = (selection, named, changed) => {
  const confined = confinedToSelection(changed);
  const key = (t) => `${t.project}:${t.file}`;
  // a test chosen by several rules keeps its first record and gains the reasons of the others
  const byKey = new Map();
  for (const t of [...(confined ? [] : selection.tests), ...named]) {
    const k = key(t);
    byKey.set(k, byKey.has(k) ? { ...byKey.get(k), why: [...(byKey.get(k).why ?? []), ...(t.why ?? [])] } : t);
  }
  const tests = [...byKey.values()];
  return { ...selection, tests, deviceFiles: confined ? [] : selection.deviceFiles, confined };
};
