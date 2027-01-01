// Whether a restart is due: the device runs something else than the card holds. It is so when a file was written (by any attempt of a run that is
// tried again), and when a loaded service or module is not the file on the card (a run that stopped before its restart). A module reports only its
// version, and a port file is not reported: after a stop those two go unnoticed when the version stayed the same.
import { hasCap, type DkEntry, type DkInfoFull, type DkSession } from '@digi/dk-session';
import { ROLE_PORT, type HeaderReader } from '../modules/header-reader.ts';
import { systemPackageReads } from '../runtime/system-package.ts';
import { leafName } from './paths.ts';

export const RESTART_LINE = 'Restart the device to load them.';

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
  /** The header bytes of the module files. */
  modules: readonly Uint8Array[];
}

/**
 * The loaded services (by name) and modules that are not the card's file: a service by the content hash it reports, a module by its version. Nothing
 * when no package runs. One MODULES request.
 */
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
  for (const head of card.modules) {
    const header = reader.header(head);
    if (header && header.role !== ROLE_PORT)
      versions.set(header.name, [...(versions.get(header.name) ?? []), header.version]);
  }
  return {
    services: (loaded.services ?? []).flatMap((svc) =>
      files.get(svc.name)?.startsWith(svc.hash) === false ? [svc.name] : [],
    ),
    modules: loaded.modules.flatMap((m) => (versions.get(m.name)?.includes(m.version) === false ? [m.name] : [])),
  };
}
