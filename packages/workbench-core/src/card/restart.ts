// Whether a restart is due: the device runs something else than the card holds. It is so when a file was written (by any attempt of a run that is
// tried again), and when the device runs something else than the card holds (a run that stopped before its restart):
// - a loaded service is not the card's file, by the content hash it reports; a loaded module is not, by its version;
// - the last boot did not load a selected module whose card file is now our build, and the reason is one such a file does not give: no file, a
//   file it cannot read or that is broken, another runtime or ABI; or a service is missing that the card holds and the device does not run.
// Not seen after a stop: a loaded module with the same version and other bytes, a port file, and a module that was refused for any other reason
// (room, a key, a kind, init, its DSP part).
import { E_CONTRACT, E_SVC_ABI, hasCap, type DkEntry, type DkInfoFull, type DkSession } from '@digi/dk-session';
import { nameHash } from '../modules/services.ts';
import { loadsName } from '../modules/loads-name.ts';
import { ROLE_PORT, type HeaderReader } from '../modules/header-reader.ts';
import { systemPackageReads } from '../runtime/system-package.ts';
import { leafName } from './paths.ts';

const RESTART_LINE = 'Restart the device to load them.';

export const restartLines = (due: boolean): string[] => (due ? [RESTART_LINE] : []);

/** The one value of a run: made by the caller that tries again or goes on after a throw, and told by each attempt. */
export function createRestartDue() {
  let due = false;
  return {
    due: (): boolean => due,
    /** A file was written, or something that runs is not the card's file. */
    set(): void {
      due = true;
    },
  };
}
export type RestartDue = ReturnType<typeof createRestartDue>;

/** What the card holds at the paths the runtime loads from. */
export interface CardNow {
  /** The service files. */
  services: readonly Pick<DkEntry, 'path' | 'hash'>[];
  /** The module files, with their header bytes. */
  modules: readonly { path: string; head: Uint8Array }[];
  /** The paths of the files that are this Workbench's build and fit the package. */
  ours?: ReadonlySet<string>;
}

/** The load codes of a file that is missing, unreadable or broken (`[load.status]` E_NOT_FOUND, E_READ, E_SHA, E_FORMAT) or built for another runtime. */
const BAD_FILE_CODES: readonly number[] = [-1, -3, -4, -5, E_CONTRACT, E_SVC_ABI];
const E_MISSING = -73;

/** The services (by name) and modules that the device runs otherwise than the card holds them. Nothing when no package runs. */
export async function runningOther(
  s: DkSession,
  info: DkInfoFull,
  reader: HeaderReader,
  card: CardNow,
): Promise<{ services: string[]; modules: string[] }> {
  const none = { services: [], modules: [] };
  if (!hasCap(info, 'MODULES')) return none;
  const loaded = await systemPackageReads(info).command('MODULES', () => s.loaded());
  if (!loaded) return none;
  const files = new Map(card.services.map((f) => [leafName(f.path), f.hash]));
  const versions = new Map<string, number[]>();
  for (const { head } of card.modules) {
    const header = reader.header(head);
    if (header && header.role !== ROLE_PORT)
      versions.set(header.name, [...(versions.get(header.name) ?? []), header.version]);
  }
  const services = (loaded.services ?? []).flatMap((svc) =>
    files.get(svc.name)?.startsWith(svc.hash) === false ? [svc.name] : [],
  );
  const modules = loaded.modules.flatMap((m) => (versions.get(m.name)?.includes(m.version) === false ? [m.name] : []));
  const { ours } = card;
  if (!ours?.size) return { services, modules };
  // what the last boot did not load
  const states = (await systemPackageReads(info).command('LOADS', () => s.loadStates())) ?? [];
  const running = new Set((loaded.services ?? []).map((svc) => svc.name));
  const toStart = new Set([...files.keys()].filter((name) => !running.has(name)).map(nameHash));
  const byName = new Map([...ours].map((path) => [loadsName(path), path]));
  for (const m of states) {
    const path = byName.get(m.name);
    const fixed =
      BAD_FILE_CODES.includes(m.result) || (m.result === E_MISSING && !m.detail[1] && toStart.has(m.detail[0]));
    if (path && fixed) modules.push(path);
  }
  return { services, modules };
}
