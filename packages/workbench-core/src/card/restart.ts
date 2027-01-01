// Whether a restart is due: a file was written (by any attempt of a run that is tried again), or a loaded service or module is not the card's file
// (a run that stopped before its restart): a service by the content hash it reports, a module by its version.
import { hasCap, type DkEntry, type DkInfoFull, type DkSession } from '@digi/dk-session';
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
}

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
  return { services, modules };
}
