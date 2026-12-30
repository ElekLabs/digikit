import type { DkInfoFull } from '@digi/dk-session';
import type { RuntimeIdentity } from './services.ts';

/**
 * By which version and service ABI modules and services are judged on a device: the system package's, not the flashed core's. A package older
 * than its identity answer was installed together with the core, so INFO's own hold for it. With no package to ask (a damaged or missing
 * one, safe mode) nothing is known: the core's words are no substitute, and nothing is judged. The firmware id names the flashed image.
 */
export function deviceRuntime(
  info: Pick<DkInfoFull, 'runtime' | 'svc_abi' | 'fw_id' | 'package' | 'safe_mode'>,
): RuntimeIdentity {
  if (!info.package && info.safe_mode) return { version: null, fingerprint: null, fw: info.fw_id };
  return {
    version: info.package?.runtime ?? info.runtime,
    fingerprint: info.package?.svcAbi ?? info.svc_abi,
    fw: info.fw_id,
  };
}
