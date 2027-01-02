// What the signal path shows of the release that Explore looks at: the chosen track, its boxes and the sums of the
// selected target's last capture.
import { createComputed, createMemo, createResource, createSignal, on } from 'solid-js';
import { topologies } from '@digi/devices/topology';
import { errorText } from '@digi/error-text';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import { boxCosts } from '@digi/workbench-core/path/box-costs.ts';
import { signalPath } from '@digi/workbench-core/path/columns.ts';
import type { StageReport } from '@digi/workbench-core/profile/stage-table.ts';
import type { TargetCapture, TargetCaptures } from '@digi/workbench-core/profile/target-captures.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';

export interface PathExplorationDeps {
  release(): { device: string; sha256: string } | undefined;
  /** The selected target; none without one. */
  target(): Target | undefined;
  captures?: TargetCaptures;
  stagesOf?(capture: TargetCapture): Promise<StageReport>;
  /** Asked while the path is on screen: the effect modules that run on the target, by site. */
  effects(): Promise<ReadonlyMap<string, string[]>> | undefined;
}

export type PathExploration = ReturnType<typeof createPathExploration>;

export function createPathExploration(deps: PathExplorationDeps) {
  const device = createMemo(() => {
    const id = deps.release()?.device;
    return registry.devices.find((candidate) => candidate.id === id);
  });
  const topology = createMemo(() => topologies[device()?.stem ?? '']);
  /** The tracks that have a path of sound. */
  const tracks = createMemo(() => {
    let number = 0;
    return (device()?.tracks ?? []).flatMap(({ kind, count, name }) =>
      topology()?.paths[kind]
        ? Array.from({ length: count }, () => ({ kind, name: name.replace('{n}', String(++number)) }))
        : [],
    );
  });
  const [chosen, choose] = createSignal(0);
  createComputed(on(device, () => choose(0), { defer: true }));
  const path = createMemo(() => {
    const of = topology();
    const track = tracks()[chosen()];
    return of && track ? signalPath(of, track.kind) : undefined;
  });

  /** The last capture of the target, when it is of the release on the page. */
  const capture = createMemo(() => {
    const target = deps.target();
    const release = deps.release();
    const last = target && deps.captures?.last(target);
    const sha256 = last?.profile.run?.firmware_sha256;
    const same = device()?.firmware.some((firmware) => {
      const hashes = [firmware.sha256, firmware.boot?.mainSha256];
      return hashes.includes(sha256) && hashes.includes(release?.sha256);
    });
    return same ? last : undefined;
  });
  const [read] = createResource(capture, async (of) => {
    try {
      const report = await deps.stagesOf?.(of);
      return { of, costs: report && boxCosts(report) };
    } catch (error) {
      return { of, failure: errorText(error) };
    }
  });
  const answer = () => {
    const last = read.latest;
    return last && last.of === capture() ? last : undefined;
  };

  const [effects] = createResource(
    () => deps.effects(),
    (asked) => asked.catch(() => new Map<string, string[]>()),
  );

  return {
    tracks,
    chosen,
    choose,
    path,
    takenAt: () => capture()?.takenAt,
    costs: () => answer()?.costs,
    failure: () => answer()?.failure,
    /** The names of the steps that a node's output goes back to. */
    feedbackFrom: (id: string) =>
      (topology()?.edges ?? [])
        .filter((edge) => edge.feedback && edge.from === id)
        .flatMap((edge) => topology()?.nodes.find((node) => node.id === edge.to)?.name ?? []),
    modulesAt: (site?: string) => effects.latest?.get(site ?? '') ?? [],
    node: (id: string) => topology()?.nodes.find((node) => node.id === id),
  };
}
