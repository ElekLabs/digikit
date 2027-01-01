import type { FirmwareHost } from '../host/host.ts';
import type { SystemPackage } from './activate-system-package.ts';
import { readSystemPackage } from './system-package-source.ts';

/** The desktop host's package source, when the host offers both the package and its planner. */
export function hostSystemPackage(firmware: FirmwareHost): (() => Promise<SystemPackage>) | undefined {
  const { systemPackage, systemPackagePlan } = firmware;
  if (!systemPackage || !systemPackagePlan) return undefined;
  return () => readSystemPackage(() => systemPackage.call(firmware), systemPackagePlan.bind(firmware));
}
