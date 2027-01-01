// Delete files from the card: DELETE each path, keep the services a remaining module needs, confirm with LIST.
import { DkError, DkSession, hasCap } from '@digi/dk-session';
import { type HeaderReader } from './header-reader.ts';
import { planDelete } from './services.ts';
import type { Emit } from './transfer-types.ts';
import { requireRuntime } from '../card/apply.ts';
import { readUpdatePhase } from '../card/kept-update.ts';
import { besideKept } from '../card/unused.ts';
import { PORT_EXT, isProvider, leafName, listModules, listPorts, listServices } from '../card/paths.ts';
import { cardFacts } from './card-facts.ts';
import { errorText } from '@digi/error-text';

/**
 * DELETE each path (one request each), then LIST to confirm each is gone. A path that is not on the card is an error before anything is sent.
 * When the card has `.dks` files (and READ works) the delete is planned first: deleting a module also deletes each `.dks` that no remaining module
 * hard-needs (`delete` event with `why: 'unused-service'`), a `.dks` that a remaining module needs is kept (`keep` event), and a needed `.dks` named
 * alone is refused before any DELETE. A failure half way names the files deleted and the files left.
 * While the needs of a file that stays are unknown, nothing is deleted as unused, and an `unchecked` event names those files.
 */
export async function deleteFiles(
  s: DkSession,
  reader: HeaderReader,
  paths: string[],
  emit: Emit = () => {},
): Promise<{ deleted: string[] }> {
  const info = await s.info();
  requireRuntime(info);
  const want = [...new Set(paths)];
  const entries = await s.list();
  const onCard = new Set(entries.map((c) => c.path));
  const missing = want.filter((p) => !onCard.has(p));
  if (missing.length) throw new DkError({ error: `not on the card: ${missing.join(', ')}`, kind: 'request' });
  let extra: string[] = [];
  let kept: { path: string; by: string[] }[] = [];
  let unchecked: string[] = [];
  // the files that are in place: a kept or saved file of an update is none of them
  const dkFiles = [
    ...(await listModules(s, info, entries)),
    ...(await listServices(s, info, entries)),
    ...(await listPorts(s, info, entries)),
  ];
  if (hasCap(info, 'READ') && dkFiles.some((c) => isProvider(c.path))) {
    const facts = await cardFacts(s, reader, dkFiles, []);
    unchecked = facts.unknown.filter((p) => !want.includes(p));
    const plan = planDelete(facts.needs, want);
    if (plan.refused.length)
      throw new DkError({
        error: plan.refused
          .map(
            (r) =>
              `${leafName(r.path)} ${r.path.endsWith(PORT_EXT) ? 'port file' : 'service'} is needed by ${r.by.map(leafName).join(', ')}. Delete that module first (its services go with it).`,
          )
          .join(' '),
        kind: 'request',
      });
    // while an update is open, a kept old file may need a service that no file in place needs
    const phase = await readUpdatePhase(s, info);
    const unused = unchecked.length > 0 || phase === 'open' ? [] : plan.delete.filter((p) => !want.includes(p));
    extra = phase === 'complete' ? await besideKept(s, reader, info, [], unused) : unused;
    kept = plan.kept;
  }
  emit({ event: 'start', device: info.port, paths: want });
  if (unchecked.length) emit({ event: 'unchecked', paths: unchecked });
  for (const k of kept) emit({ event: 'keep', path: k.path, by: k.by });
  const all = [...want, ...extra];
  const done: string[] = [];
  for (const path of all) {
    emit({ event: 'delete', path, ...(extra.includes(path) ? { why: 'unused-service' } : {}) });
    try {
      await s.delete(path);
    } catch (e) {
      const left = all.filter((p) => !done.includes(p));
      throw new DkError({
        error: `${errorText(e)}. Deleted: ${done.join(', ') || 'nothing'}. Not deleted: ${left.join(', ')}`,
        kind: e instanceof DkError ? e.kind : 'device',
      });
    }
    done.push(path);
  }
  const after = new Set((await s.list()).map((c) => c.path));
  const still = all.filter((p) => after.has(p));
  if (still.length) throw new DkError({ error: `still on the card after DELETE: ${still.join(', ')}`, kind: 'device' });
  emit({ event: 'done', deleted: all });
  return { deleted: all };
}
