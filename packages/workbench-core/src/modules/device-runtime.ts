import type { DkInfoFull } from '@digi/dk-session';
import type { RuntimeIdentity } from './services.ts';

/**
 * By which version and service ABI modules and services are judged on a device: the system package's, not the flashed core's. INFO's own
 * hold for the package only when neither says its identity: a core without the record and a package older than the answer were installed
 * together. A core with the record and a package that does not answer, or safe mode with no package to ask, leave both unknown, and nothing
 * is judged. The firmware id names the flashed image.
 */
export function deviceRuntime(
  info: Pick<DkInfoFull, 'runtime' | 'svc_abi' | 'fw_id' | 'package' | 'safe_mode' | 'core_name'>,
): RuntimeIdentity {
  if (!info.package && (info.safe_mode || info.core_name)) return { version: null, fingerprint: null, fw: info.fw_id };
  return {
    version: info.package?.runtime ?? info.runtime,
    fingerprint: info.package?.svcAbi ?? info.svc_abi,
    fw: info.fw_id,
  };
}
