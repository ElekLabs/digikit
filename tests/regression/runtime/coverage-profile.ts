/** The `series` of the `dk.profile/1` raw rows that guest coverage writes (`coverage-recorder.ts`) and the report reads (`coverage-report.ts`). */
export const COVERAGE_SERIES = 'coverage';

/** The module of a function that no module map names: the resident runtime of the image (the ship map). */
export const RUNTIME_MODULE = 'runtime';

/**
 * The key of the instruction offsets of the resident runtime: the runtime is placed by the plan of its image, so its offsets are absolute
 * addresses and its line table (`patchkit lines --plan`, `runtime-<8 hex digits>.lines.json`) is the one of the image the case ran on.
 */
export const runtimeImage = (imageSha256: string) => `${RUNTIME_MODULE}-${imageSha256.slice(0, 8)}`;

/** The offsets of the instructions a window ran in one module, sorted and delta coded (the first is the offset itself): a case runs thousands of them. */
export const encodeOffsets = (offsets: Iterable<number>): number[] => {
  const sorted = [...offsets].sort((a, b) => a - b);
  return sorted.map((o, i) => o - (sorted[i - 1] ?? 0));
};

export const decodeOffsets = (deltas: readonly number[]): number[] => {
  let at = 0;
  return deltas.map((d) => (at += d));
};

export interface MapEntry {
  cpu: string;
  addr: number;
  size: number;
  name: string;
  layer?: string;
  module?: string;
}

/** A code symbol of our own ColdFire code: not a section (`.text`), not a static (the statics of a service are upper case: `DKRT_FXP`). */
export const isFunction = (e: MapEntry) =>
  e.cpu === 'cf' &&
  e.layer !== 'anchor' &&
  e.layer !== 'fw' &&
  e.size > 0 &&
  !e.name.startsWith('.') &&
  !/^[A-Z0-9_]+$/.test(e.name);
