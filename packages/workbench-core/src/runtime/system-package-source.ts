import type { FirmwareHost } from '../host/host.ts';
import type { SystemPackage } from './activate-system-package.ts';

/** The bytes that follow the version in an envelope with flash facts (patchkit `syspkg/envelope.rs`). */
const FACTS_MAGIC = 'DKFL';

/**
 * The system package from its envelope (`patchkit syspkg envelope`): the packed runtime version, the package's flash facts when it has them,
 * the package. Each app gives its own bytes source and planner; the checks and the message are shared.
 */
export async function readSystemPackage(
  bytes: () => Promise<ArrayBuffer | undefined>,
  plan: SystemPackage['plan'],
): Promise<SystemPackage> {
  const buffer = await bytes();
  const truncated = () =>
    new Error('The system package is missing or truncated. Rebuild it from the committed runtime objects.');
  if (!(buffer instanceof ArrayBuffer) || buffer.byteLength <= 4) throw truncated();
  const view = new DataView(buffer);
  let at = 4;
  let facts = '';
  if (buffer.byteLength > 12 && new TextDecoder().decode(new Uint8Array(buffer, 4, 4)) === FACTS_MAGIC) {
    const length = view.getUint32(8);
    if (12 + length >= buffer.byteLength) throw truncated();
    facts = new TextDecoder().decode(new Uint8Array(buffer, 12, length));
    at = 12 + length;
  }
  return { runtime: view.getUint32(0), bytes: new Uint8Array(buffer, at), facts, plan };
}

/** The desktop host's package source, when the host offers both the package and its planner. */
export function hostSystemPackage(firmware: FirmwareHost): (() => Promise<SystemPackage>) | undefined {
  const { systemPackage, systemPackagePlan } = firmware;
  if (!systemPackage || !systemPackagePlan) return undefined;
  return () => readSystemPackage(() => systemPackage.call(firmware), systemPackagePlan.bind(firmware));
}
