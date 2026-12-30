// The record of a training: what `by-key/<key>.json` of the profile store keeps (the stale-key fallback and `wb pgo status` read it).
/**
 * @param {{ key: object, plan: object, inputs: object, desktop?: string, cores: { gen: string, gen2?: string }, rustc: string, sysroot: string,
 *   triple: string, features: string, profile: { path: string, sha256: string, size: number }, rawFlag: string, runs: number, libraries: string[],
 *   merge: string[], seconds: number[], gates: string[], phases: Record<string, number>, created: string, origin: object, trainedAt: number }} what
 *   `key`: `{ key, components, packages, files }` of the key computation
 */
export const trainingRecord = (what) => {
  const { key, plan } = what;
  return {
    trained_at: what.trainedAt,
    ...what.origin,
    key: key.key,
    components: key.components,
    packages: key.packages,
    ...(what.desktop === undefined ? {} : { desktop_sha256: what.desktop }),
    inputs: what.inputs,
    generated_dir: what.cores.gen,
    ...(what.cores.gen2 ? { generated_dir_2: what.cores.gen2 } : {}),
    ...plan.record,
    file_count: key.files,
    rustc_vV: what.rustc,
    sysroot: what.sysroot,
    triple: what.triple,
    features: what.features,
    profdata: what.profile,
    train_commands: {
      build_rustflags: `-Cprofile-generate=${what.rawFlag}`,
      libraries: what.libraries,
      runs: what.runs,
      merge: [...what.merge, '<raw>...'],
      workload: plan.workloadText,
    },
    [plan.kind === 'app' ? 'gate_lines' : 'run_seconds']: plan.kind === 'app' ? what.gates : what.seconds,
    phase_seconds: what.phases,
    created: what.created,
  };
};
