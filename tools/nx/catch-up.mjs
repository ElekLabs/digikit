// Catch-up by intersection (docs/TESTING.md "Catch-up after a main merge"; step 8a of docs/plans/one-to-one-declarations.md). A PR gated at
// base B; main has moved to M and was merged into the PR. Main's PRs were each gated on their own, so the PR reruns only the halves
// that both its own change (against M) selects and main's delta B..M reaches. The two sets come from test-subset.mjs: the PR's
// selection (`ran`) and the reach of `nx affected --explain` over B..M (explain.mjs). Pure: no git, no Nx.

/** `ran`: ids the PR's own gate selection runs; `reached`: ids main's delta reaches. `{ kept, left }`, both in `ran`'s order. */
export const catchUpPairs = ({ ran, reached }) => {
  const kept = [...ran].filter((id) => reached.has(id));
  return { kept, left: [...ran].filter((id) => !reached.has(id)) };
};

/** The lines of the catch-up: each kept half with why the PR selects it (`ownWhy`) and what main's delta reached it by (`mainWhy`). */
export const catchUpReport = ({ kept, left, from, to, ownWhy, mainWhy }) => [
  `test:subset: catch-up: the PR's selection against ${to} meets main's delta ${from}..${to}: ${kept.length} of ${kept.length + left.length} halves`,
  ...(kept.length
    ? kept.map((id) => `  catch-up ${id}: own ${ownWhy(id)}; main ${mainWhy(id)}`)
    : ['test:subset: catch-up: intersection empty: merge as is']),
  ...(left.length ? [`  not reached by main's delta, replayed from the gate: ${left.length} halves`] : []),
];
