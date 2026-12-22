// What a re-proof after main moved needs (`gate --explain --reprove-from SHA`): the device gate already ran the branch at SHA, so a task whose
// key moved is proved again only when the changes since SHA select it. Decision logic only; the selection and the keys come from test-subset.mjs.

/**
 * `{ rerun, proven }` over `tasks`. A task reruns when its key could not be computed (`unkeyed`: cold lanes over-prove, never skip) or its cache status is unknown (`unknown`: a lookup that could not tell), or when
 * its key definitely moved (`moved`: a known miss, never an unknown status) and the selection since the gated head (`selectedSince`) holds it. Any other task needs nothing: it either kept its
 * key, or the gate already proved it and nothing since selects it (`proven` holds those whose key moved).
 */
export const splitReprove = ({ tasks, moved, selectedSince, unkeyed = new Set(), unknown = new Set() }) => {
  const rerun = [];
  const proven = [];
  for (const id of tasks) {
    if (unkeyed.has(id) || unknown.has(id) || (moved.has(id) && selectedSince.has(id))) rerun.push(id);
    else if (moved.has(id)) proven.push(id);
  }
  return { rerun, proven };
};

/** The report lines for the tasks the gate proved already: a count and the short sha, the list under `why`. */
export const provenLines = (proven, sha, why = false) =>
  !proven.length
    ? []
    : why
      ? proven.map((id) => `  reproved by the gate at ${sha}: ${id}`)
      : [`test:subset: ${proven.length} tasks reproved by the gate at ${sha} (--why lists them)`];

/**
 * The commit a re-proof starts from: `{ commit }` (full sha) or `{ error }`. `passed`: passedGates' list, newest first; `from`: the commit asked
 * for, or undefined for the newest passed one that is an ancestor of HEAD. Effects come in: `full(ref)` the full sha or null, `isAncestor(sha)`.
 */
export const gatedHead = ({ passed, from, full, isAncestor }) => {
  const held = passed.length
    ? `the history holds passed gates at ${passed
        .slice(0, 5)
        .map((p) => p.commit)
        .join(', ')}`
    : 'the history holds no passed gate';
  if (from === undefined) {
    for (const { commit } of passed) {
      const sha = full(commit);
      if (sha && isAncestor(sha)) return { commit: sha };
    }
    return {
      error: `gate: no passed device gate is recorded for an ancestor of HEAD (${held}); run the gate or pass --reprove-from <commit>`,
    };
  }
  const sha = full(from);
  if (!sha) return { error: `gate: --reprove-from ${from} does not resolve to a commit` };
  if (!passed.some((p) => sha.startsWith(p.commit)))
    return { error: `gate: no passed device gate (level all or merge, exit status 0) is recorded at ${from}; ${held}` };
  if (!isAncestor(sha)) return { error: `gate: --reprove-from ${from} is not an ancestor of HEAD` };
  return { commit: sha };
};
