// What the signal path shows of the release that Explore looks at: the chosen source, its boxes and the sums of the
// selected target's last capture.
import { createComputed, createMemo, createResource, createSignal, on } from 'solid-js';
import { topologies } from '@digi/devices/topology';
import { errorText } from '@digi/error-text';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import { sameRelease } from '@digi/workbench-core/data/firmware-hash.ts';
import { boxCosts } from '@digi/workbench-core/path/box-costs.ts';
import { loadLine } from '@digi/workbench-core/path/load-line.ts';
import { pictureOf } from '@digi/workbench-core/path/picture.ts';
import { stepPage } from '@digi/workbench-core/path/step-page.ts';
import { sourcesOf } from '@digi/workbench-core/path/sources.ts';
import type { CalibrationDoc } from '@digi/workbench-core/profile/calibration-view.ts';
import type { StageReport } from '@digi/workbench-core/profile/stage-table.ts';
import {
  givesSoundChipLoad,
  type TargetCapture,
  type TargetCaptures,
} from '@digi/workbench-core/profile/target-captures.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { ExploreItem } from '../exploration';

export interface PathExplorationDeps {
  release(): { device: string; firmware: string; sha256: string } | undefined;
  /** The selected target; none without one. */
  target(): Target | undefined;
  /** The hash of the image that the selected target runs, once it is identified. */
  targetImage(): string | undefined;
  captures?: TargetCaptures;
  stagesOf?(capture: TargetCapture, calibration?: CalibrationDoc): Promise<StageReport>;
  /** The calibration that applies to a capture; a change of it reads the sums again. */
  calibrationOf?(capture: TargetCapture): CalibrationDoc | undefined;
  /** The id of the box whose page is open. */
  open(): string | undefined;
  /** The page of the DSP function of that name; none when the release's database has none. */
  findFunction(name: string): Promise<ExploreItem | undefined>;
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
  const sources = createMemo(() => {
    const of = topology();
    return of ? sourcesOf(device()!.tracks, of) : [];
  });
  const [chosen, choose] = createSignal(0);
  createComputed(on(device, () => choose(0), { defer: true }));
  const path = createMemo(() => {
    const of = topology();
    const source = sources()[chosen()];
    return of && source ? pictureOf(of, device()!.stem, source.picture) : undefined;
  });

  /** Whether a hash names the release on the page: the one rule for what of a target may show on it. */
  const shownRelease = (hash?: string) => sameRelease(device()?.firmware ?? [], hash, deps.release()?.sha256);

  /** The last capture of the target, when it is of the release on the page. */
  const capture = createMemo(() => {
    const target = deps.target();
    const last = target && deps.captures?.last(target);
    return shownRelease(last?.profile.run?.firmware_sha256) ? last : undefined;
  });
  const costsAsked = () => {
    const of = capture();
    return of && { of, calibration: deps.calibrationOf?.(of) };
  };
  const [read] = createResource(costsAsked, async ({ of, calibration }) => {
    try {
      const report = await deps.stagesOf?.(of, calibration);
      return { of, costs: report && boxCosts(report) };
    } catch (error) {
      return { of, failure: errorText(error) };
    }
  });
  const answer = () => {
    const last = read.latest;
    return last && last.of === capture() ? last : undefined;
  };

  const effectsAsked = createMemo(() => deps.effects());
  const [effects] = createResource(effectsAsked, async (question) => ({
    question,
    sites: await question.catch(() => new Map<string, string[]>()),
  }));
  /** The modules of the target, when it runs the release on the page; an answer of another target is gone. */
  const modulesAt = (site?: string) => {
    const last = effects.latest;
    const current = last && last.question === effectsAsked() && shownRelease(deps.targetImage());
    return (current ? last.sites.get(site ?? '') : undefined) ?? [];
  };

  const targetCounts = () => {
    const target = deps.target();
    return target && givesSoundChipLoad(target);
  };
  /** The release on which the picture was checked, when the page shows another one. */
  const checkedOn = () => {
    const readOn = topology()?.readOn;
    return readOn === deps.release()?.firmware ? undefined : readOn;
  };

  const openNode = () => topology()?.nodes.find((node) => node.id === deps.open());
  const [found] = createResource(
    () => {
      const name = openNode()?.fn;
      const release = deps.release()?.sha256;
      return name && release ? { name, release } : false;
    },
    async (asked) => ({ ...asked, item: await deps.findFunction(asked.name).catch(() => undefined) }),
  );

  return {
    /** The function page of the open box, when there is one. */
    functionPage: () => {
      const last = found.latest;
      return last && last.name === openNode()?.fn && last.release === deps.release()?.sha256 ? last.item : undefined;
    },
    sources,
    chosen,
    choose,
    /** What names the picture with the release. */
    picture: () => sources()[chosen()]?.picture,
    path,
    costs: () => answer()?.costs,
    failure: () => answer()?.failure,
    modulesAt,
    nameOf: (id: string) => topology()?.nodes.find((node) => node.id === id)?.name,
    load: () =>
      loadLine({
        takenAt: capture()?.takenAt,
        costs: answer()?.costs,
        targetCounts: targetCounts(),
        targetRunsRelease: shownRelease(deps.targetImage()),
        checkedOn: checkedOn(),
      }),
    step: (id: string) => {
      const picture = path();
      const of = topology();
      if (!picture || !of) return;
      const edges = picture.lines.flatMap((line) => line.edges);
      const shown = new Set(picture.boxes.map((box) => box.node.id));
      const input = { topology: of, shown, edges, frames: picture.frames, costs: answer()?.costs };
      return stepPage({ ...input, targetCounts: targetCounts() }, id);
    },
  };
}
