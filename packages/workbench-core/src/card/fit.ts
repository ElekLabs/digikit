// Whether a build of ours fits a system package: the one question of everyone who writes a module, service or port file to a card. The package is
// the one on the card (`deviceRuntime`), or the one the operation brings.
import { runtimeAccepts } from '@digi/dk-session';
import type { RuntimeIdentity } from '../modules/services.ts';

/**
 * A module or a service file by its header: the runtime version it was built for, and the service ABI of a service. 0 for both: the file states
 * none (a service in C has no `dk_svc_abi`; the runtime's loader accepts it too, RealRegistry::abi_ok). An `rt` that says nothing is not judged
 * here.
 */
export function buildFits({ builtFor, abi = 0 }: { builtFor?: number; abi?: number }, rt: RuntimeIdentity): boolean {
  if (rt.version === null) return true;
  if (builtFor && !runtimeAccepts(rt.version, builtFor)) return false;
  return rt.fingerprint === null || abi === 0 || abi === rt.fingerprint;
}

/**
 * A port file states no version and no ABI, and it serves the services of the build it is from: it fits where one of them does. Else the card
 * keeps its own, as it keeps its services.
 */
export const portsFit = (services: readonly { builtFor: number; abi: number }[], rt: RuntimeIdentity): boolean =>
  services.length === 0 || services.some((s) => buildFits(s, rt));
