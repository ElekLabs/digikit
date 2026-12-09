import type { FirmwareHost } from '../host/host.ts';
import type { SystemPackage } from './activate-system-package.ts';

/**
 * The system package from its envelope (`patchkit syspkg envelope`): the packed runtime version (4 bytes, big endian) in front of the package.
 * Each app gives its own bytes source and planner; the checks and the message are shared.
 */
export async function readSystemPackage(
  bytes: () => Promise<ArrayBuffer | undefined>,
  plan: SystemPackage['plan'],
): Promise<SystemPackage> {
  const buffer = await bytes();
  if (!(buffer instanceof ArrayBuffer) || buffer.byteLength <= 4)
    throw new Error('The system package is missing or truncated. Rebuild it from the committed runtime objects.');
  return { runtime: new DataView(buffer).getUint32(0), bytes: new Uint8Array(buffer, 4), plan };
}

/** The desktop host's package source, when the host offers both the package and its planner. */
export function hostSystemPackage(firmware: FirmwareHost): (() => Promise<SystemPackage>) | undefined {
  const { systemPackage, systemPackagePlan } = firmware;
  if (!systemPackage || !systemPackagePlan) return undefined;
  return () => readSystemPackage(() => systemPackage.call(firmware), systemPackagePlan.bind(firmware));
}
