import type { FirmwareHit, FirmwareResults } from '@digi/workbench-core/host/firmware-index.ts';
import type { ExploreItem } from './exploration';

/** A function hit comes via the parameter of the results when they name exactly one. */
export function hitItem(results: FirmwareResults, hit: FirmwareHit): ExploreItem {
  const only = results.parameters.length === 1 ? results.parameters[0]!.id : undefined;
  return { kind: 'function', cpu: hit.cpu, entry: hit.entry, via: only };
}

/** The results in the order the list shows them. */
export function resultItems(results: FirmwareResults): ExploreItem[] {
  return [
    ...results.parameters.map((found): ExploreItem => ({ kind: 'parameter', id: found.id })),
    ...[...results.dsp.hits, ...results.main.hits].map((hit) => hitItem(results, hit)),
  ];
}
