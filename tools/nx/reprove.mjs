// What a re-proof after main moved needs (`gate --explain --reprove-from SHA`): the device gate already ran the branch at SHA, so a task whose
// key moved is proved again only when the changes since SHA select it. Decision logic only; the selection and the keys come from test-subset.mjs.

/**
 * `{ rerun, proven }` over `tasks`. A task reruns when its key could not be computed (`unkeyed`: cold lanes over-prove, never skip), or when
 * its key moved (`moved`) and the selection since the gated head (`selectedSince`) holds it. Any other task needs nothing: it either kept its
 * key, or the gate already proved it and nothing since selects it (`proven` holds those whose key moved).
 */
export const splitReprove = ({ tasks, moved, selectedSince, unkeyed = new Set() }) => {
  const rerun = [];
  const proven = [];
  for (const id of tasks) {
    if (unkeyed.has(id) || (moved.has(id) && selectedSince.has(id))) rerun.push(id);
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
