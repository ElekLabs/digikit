// The folders of the card store (modules, services, ports), their paths and their listings.
import { isFolderEntry, hasCap } from '@digi/dk-session';
import type { DkEntry, DkInfoFull, DkSession } from '@digi/dk-session';

/** The store folder of the modules; a store of version 3 also has `samples/` (and the Samples mode lists that one). */
export const MODULES_FOLDER = 'modules/';

/** The files under `folder` (no folder entries): by prefix when the runtime has FOLDERS, else all entries, filtered here; `all` is a listing the caller already has (one LIST per read). */
async function filesUnder(folder: string, s: DkSession, info: DkInfoFull, all?: DkEntry[]): Promise<DkEntry[]> {
  const entries = all ?? (hasCap(info, 'FOLDERS') ? await s.list(folder) : await s.list());
  return entries.filter((e) => e.path.startsWith(folder) && !isFolderEntry(e));
}

/** The module files of the store (the files under `modules/`). */
export const listModules = (s: DkSession, info: DkInfoFull, all?: DkEntry[]): Promise<DkEntry[]> =>
  filesUnder(MODULES_FOLDER, s, info, all);

/** The store folder of the services and their file extension. */
export const SERVICES_FOLDER = 'services/';

export const SERVICE_EXT = '.dks';

/** The store path of a service: `services/<stem>.dks`. */
export const servicePath = (stem: string): string => `${SERVICES_FOLDER}${stem}${SERVICE_EXT}`;

/** The service files of the store (the files under `services/`). */
export const listServices = (s: DkSession, info: DkInfoFull, all?: DkEntry[]): Promise<DkEntry[]> =>
  filesUnder(SERVICES_FOLDER, s, info, all);

/** The store folder of the port files and their file extension. */
export const PORTS_FOLDER = 'ports/';

export const PORT_EXT = '.dkport';

/** The store path of a port file: `ports/<stem>.dkport` (`<stem>` is `<device>-<version>`). */
export const portPath = (stem: string): string => `${PORTS_FOLDER}${stem}${PORT_EXT}`;

/** The port files of the store (the files under `ports/`). */
export const listPorts = (s: DkSession, info: DkInfoFull, all?: DkEntry[]): Promise<DkEntry[]> =>
  filesUnder(PORTS_FOLDER, s, info, all);

/** The files of the store that provide something other files need: the service files and the port files. */
export const isProvider = (path: string): boolean => path.endsWith(SERVICE_EXT) || path.endsWith(PORT_EXT);

/** The name of a file for a person: `modules/tool/digikit-pluck.dkm` is `digikit-pluck`, `services/fx.dks` is `fx`. */
export const leafName = (path: string): string => (path.split('/').pop() ?? path).replace(/\.dk(m|s|port)$/, '');
