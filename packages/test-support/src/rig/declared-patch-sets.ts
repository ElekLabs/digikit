/**
 * The undeclared-patch-set guard. A device test boots a patch set of its device (`devices/<stem>.toml` `[patch_sets]`), or reads its members, and its
 * Nx cache key holds only the sets its `runtimeAcceptance` record names in `patchSets` (default `["emulator"]`; tools/nx/device-test-keys.mjs). A test
 * that boots another one would replay a cached result when that set changes. tools/nx/device-tests.mjs puts the list in `DIGI_DECLARED_PATCH_SETS` for
 * the task (comma separated; `*` for a full or merge key, which holds every set); `DIGI_DECLARED_RECORD` names the record to fix. Without the variable (`dk:dev`, a direct Vitest run, a host test) nothing is checked.
 * `DIGI_RECORD_PATCH_SETS` holds the record's sets whatever the key holds. A record that declares exactly one set is the default of every call that names none (`patchSetOf`): code names a set only in a file whose record declares several.
 */

/** The declared sets of the task, or null when the run is not an Nx device task. */
function declared(env: NodeJS.ProcessEnv): string[] | null {
  const raw = env.DIGI_DECLARED_PATCH_SETS;
  return raw === undefined ? null : raw.split(',').filter(Boolean);
}

/** Throws, naming the set and the record, when the task did not declare `set`. */
export function requirePatchSet(set: string, env: NodeJS.ProcessEnv = process.env): void {
  const list = declared(env);
  if (!list || list.includes('*') || list.includes(set)) return;
  const where = env.DIGI_DECLARED_RECORD ?? 'the test project';
  throw new Error(
    `undeclared patch set ${set}: this device test boots or reads it, but its cache key holds only ${list.join(', ') || 'no set'}, so a stale result would replay when it changes. Fix: add "${set}" to \`patchSets\` of the runtimeAcceptance record in ${where}.`,
  );
}

/** The sets the records name (`DIGI_RECORD_PATCH_SETS`), which hold whatever the key holds: a patchkit-live key carries `*` in `DIGI_DECLARED_PATCH_SETS`. Null outside an Nx device task. */
function recorded(env: NodeJS.ProcessEnv): string[] | null {
  const raw = env.DIGI_RECORD_PATCH_SETS;
  return raw === undefined ? null : raw.split(',').filter(Boolean);
}

/**
 * The patch set of a call: the one it names, else the record's set when the record declares exactly one, else `emulator`; checked against the
 * key's guard. A default that the record does not declare throws, so a `*` key never boots a set the test did not name.
 */
export function patchSetOf(requested?: string, env: NodeJS.ProcessEnv = process.env): string {
  const list = recorded(env);
  const set = requested ?? (list?.length === 1 ? list[0]! : 'emulator');
  if (requested === undefined && list && !list.includes(set)) {
    throw new Error(
      `patch set ${set} is the default of a call that names none, but the record declares ${list.join(', ')}: name the set in the call.`,
    );
  }
  requirePatchSet(set, env);
  return set;
}
