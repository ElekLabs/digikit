// The services and port files of the card that no module there needs: the delete of them, which comes after the writes of an Install or a card step.
import { hasCap, type DkEntry, type DkInfoFull, type DkSession } from '@digi/dk-session';
import type { HeaderReader } from '../modules/header-reader.ts';
import type { Need } from '../modules/services.ts';
import type { Emit, LibraryModule } from '../modules/transfer-types.ts';
import { listModules, listPorts, listServices } from './paths.ts';
import { OLD_FOLDERS, readUpdatePhase } from './kept-update.ts';
import { cardFacts } from '../modules/card-facts.ts';
import { isCancelled } from '../modules/backend.ts';

/**
 * A `.dks` or `.dkport` that no `.dkm` on the card hard-needs (directly or through another service) is not wanted any more: delete it. It comes
 * after the writes that the caller asked for, so it never fails them: nothing is deleted while the needs of a file are unknown, or when the card
 * does not give all that is needed to know them (busy, no reply).
 */
export async function removeUnusedServices(
  s: DkSession,
  reader: HeaderReader,
  info: DkInfoFull,
  library: LibraryModule[],
  emit: Emit,
  /** The module, service and port files of the card, for a caller that knows them; else they are listed. */
  listing?: DkEntry[],
): Promise<void> {
  // without READ the headers of the card files cannot be read
  if (!hasCap(info, 'READ')) return;
  let unused = await unusedProviders(s, reader, info, library, listing);
  if (!unused.length) return;
  const phase = await readUpdatePhase(s, info);
  if (phase === 'open') return;
  if (phase === 'complete') unused = await besideKept(s, reader, info, library, unused);
  for (const path of unused) {
    emit({ event: 'delete', path, why: 'unused-service' });
    await s.delete(path);
  }
}

/**
 * Of `unused`, those that no file kept for the way back needs either. The way back brings back only what the update replaced, so a service that it
 * did not replace has to stay for an old module. None when the needs of a kept file can't be known.
 */
export async function besideKept(
  s: DkSession,
  reader: HeaderReader,
  info: DkInfoFull,
  library: LibraryModule[],
  unused: string[],
): Promise<string[]> {
  if (!unused.length) return unused;
  try {
    const all = await s.list();
    const cardNow = [
      ...(await listModules(s, info, all)),
      ...(await listServices(s, info, all)),
      ...(await listPorts(s, info, all)),
    ];
    const kept = all.filter((e) => OLD_FOLDERS.some((f) => e.path.startsWith(f)) && /\.dk[ms]$/.test(e.path));
    const old = await cardFacts(s, reader, kept, library);
    if (old.unknown.length) return [];
    const { provides, needs } = await cardFacts(s, reader, cardNow, library);
    // every need of a kept file counts, a service's too, and what the services of the card need in turn
    const wanted = neededHashes([...moduleNeeds(needs), ...old.needs.flatMap((n) => n.needs)], needs, provides);
    return unused.filter((path) => !wanted.has(provides[path]!));
  } catch (e) {
    if (isCancelled(e)) throw e;
    return [];
  }
}

/** The `.dks` and `.dkport` files of the card that no `.dkm` there needs; none when that can't be known. */
async function unusedProviders(
  s: DkSession,
  reader: HeaderReader,
  info: DkInfoFull,
  library: LibraryModule[],
  listing?: DkEntry[],
): Promise<string[]> {
  try {
    const card = listing ?? [
      ...(await listModules(s, info)),
      ...(await listServices(s, info)),
      ...(await listPorts(s, info)),
    ];
    const facts = await cardFacts(s, reader, card, library);
    if (facts.unknown.length) return [];
    const wanted = neededHashes(moduleNeeds(facts.needs), facts.needs, facts.provides);
    return card.flatMap(({ path }) => {
      const hash = facts.provides[path];
      return hash === undefined || wanted.has(hash) ? [] : [path];
    });
  } catch (e) {
    if (isCancelled(e)) throw e;
    return [];
  }
}

const moduleNeeds = (needs: { path: string; needs: Need[] }[]): Need[] =>
  needs.filter((n) => n.path.endsWith('.dkm')).flatMap((n) => n.needs);

/** The service name hashes that `roots` hard-need, and those of the `.dks` files they need, and so on. */
function neededHashes(
  roots: readonly Need[],
  needs: { path: string; needs: Need[] }[],
  provides: Record<string, number>,
): Set<number> {
  const wanted = new Set<number>();
  const byHash = new Map(Object.entries(provides).map(([path, hash]) => [hash, path]));
  const queue = [...roots];
  while (queue.length) {
    const n = queue.pop()!;
    if (!n.hard || wanted.has(n.hash32)) continue;
    wanted.add(n.hash32);
    const path = byHash.get(n.hash32);
    if (path) queue.push(...(needs.find((x) => x.path === path)?.needs ?? []));
  }
  return wanted;
}
