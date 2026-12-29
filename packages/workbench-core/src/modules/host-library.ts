// The built library of a device as a host gives it (`LibraryHost.scan` and `read`: `out/modules/<device>/`, or the folder of `--library`): the modules, the
// services as built and the port files, and the inputs of a service-aware install made from them. The command line's Transfer commands and its flash
// (`wb transfer install`, `wb flash`) read the library here; the app reads the same files through the Transfer backend (it compiles first).
import { RUNTIME_SERVICE_NAMES, fileHashHex, type DkInfoFull } from '@digi/dk-session';
import type { LibraryHost } from '../host/host.ts';
import type { DkNeeds } from './dkneeds.ts';
import { libraryModule } from './library-module.ts';
import { nameHash, portFileOf, serviceFileOf } from './services.ts';
import type { InstallDeps, LibraryModule } from './transfer-types.ts';
import { PORT_EXT, SERVICE_EXT } from './card-store.ts';

export interface HostLibrary {
  modules: LibraryModule[];
  services: NonNullable<ReturnType<typeof serviceFileOf>>[];
  ports: NonNullable<ReturnType<typeof portFileOf>>[];
}

/** Every module, service and port file of `device` in the host's library; a file that is none of them is left out. */
export async function loadHostLibrary(
  library: Pick<LibraryHost, 'scan' | 'read'>,
  device: string,
  needs: DkNeeds,
): Promise<HostLibrary> {
  const out: HostLibrary = { modules: [], services: [], ports: [] };
  for (const f of await library.scan(device)) {
    const bytes = new Uint8Array(await library.read(device, f.path));
    const stem = (ext: string) => (f.path.split('/').pop() ?? f.path).slice(0, -ext.length);
    if (f.path.endsWith(SERVICE_EXT)) {
      const s = serviceFileOf(needs, stem(SERVICE_EXT), bytes, fileHashHex(bytes));
      if (s) out.services.push(s);
    } else if (f.path.endsWith(PORT_EXT)) {
      const p = portFileOf(needs, stem(PORT_EXT), bytes, fileHashHex(bytes));
      if (p) out.ports.push(p);
    } else {
      const m = await libraryModule(needs, bytes, (b) => needs.of(b));
      if (m) out.modules.push(m);
    }
  }
  return out;
}

/** The inputs of a service-aware install or service refresh over `library`, for the runtime a device reports. */
export function hostInstallDeps(library: HostLibrary, needs: DkNeeds): InstallDeps {
  return {
    services: library.services,
    ports: library.ports,
    runtimeIdentity: (i: DkInfoFull) => ({ version: i.runtime, fingerprint: i.svc_abi, fw: i.fw_id }),
    runtimeServices: new Set(RUNTIME_SERVICE_NAMES.map(nameHash)),
    needsOf: (b) => needs.of(b),
  };
}
