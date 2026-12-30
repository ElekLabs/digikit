// The card against the library, for the modules the runtime refused as built for another runtime (`modules/stale-modules.ts`): the rows to match a
// refused file with its library module, and the update (install from the library, then ONE restart). Both go through the transfer backend: its install
// builds the module from source, uploads it with the services and port file it needs and verifies it; `addToBootSelection` restarts and reads the verdict.
import type { DkSession, ModuleState } from '@digi/dk-session';
import { checkCardFile } from '../library/compatibility.ts';
import { headerWithKeys, listModules } from '../modules/card-store.ts';
import type { HeaderReader } from '../modules/header-reader.ts';
import { cardHeader, matchCard } from '../modules/match-card.ts';
import { conflictText } from '../modules/migration.ts';
import type { LibraryModule, TransferEvent, TransferRow } from '../modules/transfer-types.ts';
import type { TransferBackendApp } from './transfer-backend.ts';
import { eventText } from './transfer-core.ts';
import { currentSelection } from './boot-selection.ts';
import { errorText } from '@digi/error-text';
import type { Note } from '../library/module-compiler.ts';

/** What the update asks of the transfer backend. */
export type StaleBackend = Pick<TransferBackendApp['transferBackend'], 'list' | 'install' | 'addToBootSelection'>;

/**
 * Build the library modules `ids` for the device without installing them, so that the update finds them in the build cache. Answers the lines of the
 * modules that did not build.
 */
export async function compileStaleModules(
  load: TransferBackendApp['loadCompiled'],
  device: string,
  ids: string[],
  signal: AbortSignal,
): Promise<string[]> {
  const failures: string[] = [];
  await load(
    device,
    ids,
    (e) => {
      if (e.event === 'compile-failed') failures.push(eventText(e));
    },
    undefined,
    signal,
  );
  return failures;
}

/** The files of the card as the Transfer list has them: the library's modules and the card-only files. */
export async function cardRows(backend: StaleBackend): Promise<TransferRow[]> {
  const view = await backend.list();
  return [...view.modules, ...view.card_only];
}

/** What came of one module: it loads now, or why not. */
export interface UpdateOutcome {
  id: string;
  ok: boolean;
  reason?: string;
}

export interface StaleUpdate {
  outcomes: UpdateOutcome[];
  /** The runtime's load codes after the restart; none when nothing was installed and so nothing restarted. */
  states?: ModuleState[];
}

/**
 * Install the library modules `ids` on the card and restart once. A module that does not build, or that the service check refuses, is left out and told;
 * the rest go on. The runtime's own verdict after the restart is each module's outcome.
 */
export async function updateStaleModules(
  backend: StaleBackend,
  ids: string[],
  emit: (e: TransferEvent) => void = () => {},
  note?: Note,
): Promise<StaleUpdate> {
  const rows = await cardRows(backend);
  // the install puts the build (and moves the old file) to the target path
  const pathOf = (id: string) => rows.find((r) => r.id === id && r.on_card !== 'no')?.target_path;
  const left = new Map<string, string>();
  const installed = await backend.install(ids, emit, note);
  for (const c of installed.conflicts) left.set(c.id, conflictText([c]));
  for (const id of installed.failed) left.set(id, 'did not build');
  for (const r of installed.refused) left.set(r.module, `refused by the service check (${r.kind}: ${r.service})`);
  const going = ids.filter((id) => !left.has(id));
  for (const id of going) if (!pathOf(id)) left.set(id, 'is not on the card');
  const paths = going.flatMap((id) => pathOf(id) ?? []);
  const outcomes = (failed: Map<string, string>): UpdateOutcome[] =>
    ids.map((id) => ({ id, ok: !failed.has(id), ...(failed.has(id) && { reason: failed.get(id) }) }));
  if (paths.length === 0) return { outcomes: outcomes(left) };
  const restarted = await backend.addToBootSelection(paths, emit);
  for (const f of restarted.failed) {
    const id = going.find((i) => pathOf(i) === f.path);
    if (id) left.set(id, f.reason);
  }
  return { outcomes: outcomes(left), states: restarted.loads };
}

/**
 * The library modules in the card's boot selection whose file a runtime of version `runtime` refuses as built for another one, judged from the file
 * headers by the loader's own rule (`checkCardFile`): for the time before the restart that brings that runtime's system package, when there is no
 * load verdict yet. A module that is not selected is not loaded, so it keeps its file. `unread`: why the selection could not be read; then no module
 * is named. Only the file at the module's own path counts: a second copy, or a file in the old layout, is left to the update after the boot.
 */
export async function staleOnCard(
  s: DkSession,
  reader: HeaderReader,
  library: LibraryModule[],
  runtime: number,
): Promise<{ ids: string[]; unread?: string }> {
  let selected: Set<string>;
  try {
    selected = new Set(await currentSelection(s));
  } catch (e) {
    return { ids: [], unread: errorText(e) };
  }
  if (selected.size === 0) return { ids: [] };
  const info = await s.info();
  const headers = new Map<string, Uint8Array>();
  for (const { path } of await listModules(s, info))
    if (selected.has(path)) headers.set(path, await headerWithKeys(s, path));
  const files = [...headers].map(([path, bytes]) => ({ path, header: cardHeader(reader, bytes) }));
  const ids = [...matchCard(files, library)].flatMap(([path, match]) =>
    match.kind === 'module' &&
    match.module.path === path &&
    checkCardFile(reader, headers.get(path)!, runtime).kind === 'refused'
      ? [match.module.id]
      : [],
  );
  return { ids };
}
