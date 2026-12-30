import type { Device } from '../firmware-inputs.ts';
import { loadedCodeRange } from './device-data.ts';

/**
 * The ranges the daemon records guest coverage for when `DIGI_COVERAGE=1`: everything above the firmware's own image (`loadedCodeRange`), where the
 * runtime, the system package, the modules and the services of the card load. Undefined when coverage is off. A session sends them before its first load, so the
 * boot and every later reload are recorded (`coverage.start` of the daemon keeps the ranges for each runtime it installs).
 */
export function coverageRanges(device: Device, firmware: string): [number, number][] | undefined {
  if (process.env.DIGI_COVERAGE !== '1') return undefined;
  return [loadedCodeRange(device, firmware)];
}

/** Starts the recording on a daemon client when `DIGI_COVERAGE=1`. A client without the coverage calls (a test double) is never asked. */
export async function startCoverage(
  client: { coverageStart?: (ranges: [number, number][]) => Promise<unknown> },
  device: Device,
  firmware: string,
): Promise<void> {
  const ranges = coverageRanges(device, firmware);
  if (ranges && typeof client.coverageStart === 'function') await client.coverageStart(ranges);
}
