// The one step that brings the card files to the wanted state, on every route: read the card, put our modules where they belong (placement.ts), plan
// (update-plan.ts), check the room, write and verify, delete the services that no module needs (unused.ts), and say whether a restart is due
// (restart.ts). A file that already has the bytes is not written, so a run that stops is completed by the next one. It does not know whether a
// flash came before it.
// With a package that is brought, it is the step before that package is written: the card files go with it, also while an update is open, and it
// deletes nothing. Without one, an open update holds the card as it is (kept-update.ts).
import { fileHashHex, hasCap, storeSpace, type DkEntry, type DkSession } from '@digi/dk-session';
import { readCardFile } from './read.ts';
import { wholeHead, type CardFile } from './contents.ts';
import { listModules, listPorts, listServices, isProvider, SERVICE_EXT } from './paths.ts';
import { anyMisplaced, applyMigration, planMigration, type MigrationPlan } from './placement.ts';
import { createRestartDue, runningOther, type RestartDue } from './restart.ts';
import { OPEN_UPDATE_TEXT, readUpdatePhase } from './kept-update.ts';
import { keepsBytes, requireRuntime, writeCardFiles } from './apply.ts';
import type { HeaderReader } from '../modules/header-reader.ts';
import type { Emit, InstallDeps, LibraryModule } from '../modules/transfer-types.ts';
import type { RuntimeIdentity } from '../modules/services.ts';
import { SYSTEM_PACKAGE_PATH } from '../runtime/system-package.ts';
import { freeText } from '../modules/backend.ts';
import { buildsWanted, isOwnModule, moduleId, planCardUpdate, roomNeeded, type CardUpdatePlan } from './update-plan.ts';
import { isBuilt } from '../modules/library-module.ts';
import type { CardWrite, NotUpdated } from './providers.ts';
import { removeUnusedServices } from './unused.ts';

/** The package that is brought: what the card files must fit. */
export interface BroughtPackage {
  runtime: number;
  bytes: Uint8Array;
}

/**
 * The library of the device: its services and port files, and with them the modules, of which those that `wanted` names are built. `failed`: the
 * ones that did not build.
 */
export type CardUpdateLibrary = (
  wanted: (deps: InstallDeps) => string[],
) => Promise<{ library: LibraryModule[]; failed: string[]; deps: InstallDeps }>;

export interface CardUpdateResult {
  /** The files written: modules, services and port files. */
  written: string[];
  updated: string[];
  notUpdated: NotUpdated[];
  /** The device runs something else than the card holds. */
  restartDue: boolean;
  /** An update is open and no package was brought: the card was not changed. */
  waiting?: true;
}

/** The one service ABI of the library's services: they are built with the package. null: none states one. */
function serviceAbi(deps: InstallDeps): number | null {
  const abis = [...new Set(deps.services.map((s) => s.abi).filter((a) => a !== 0))];
  if (abis.length > 1) throw new Error('the library has services of different builds');
  return abis[0] ?? null;
}

/** Where digikit's modules of the card belong, by id: the path of the library's build. */
function pathsWanted(modules: CardFile[], reader: HeaderReader, library: LibraryModule[]): Map<string, string> {
  const built = new Map(library.filter(isBuilt).map((m) => [m.id, m]));
  return new Map(
    modules.flatMap((card) => {
      const id = moduleId(card, reader);
      const module = id && isOwnModule(id) ? built.get(id) : undefined;
      return module && module.group !== null ? [[module.id, module.path] as const] : [];
    }),
  );
}

/** The module files as they are after the moves. */
const placedAt = (modules: CardFile[], moves: MigrationPlan['moves']): CardFile[] =>
  modules.flatMap((card) => {
    const move = moves.find((m) => m.from === card.path);
    return !move ? [card] : move.duplicate ? [] : [{ ...card, path: move.to }];
  });

/** A package that cannot say what it is: nothing says what would fit, so each file that differs is named and none is written. */
const needsTheUpdate = (plan: CardUpdatePlan): CardUpdatePlan => ({
  writes: [],
  kept: [],
  updated: [],
  notUpdated: [...plan.notUpdated, ...plan.writes.map((w) => ({ name: w.id, reason: 'needs the update' as const }))],
});

export async function updateCardFiles(input: {
  session: DkSession;
  reader: HeaderReader;
  load: CardUpdateLibrary;
  /** Absent: nothing is brought, the package on the card is what the files must fit. */
  brought?: BroughtPackage;
  /** The step of an update that keeps the old files: called before the first write with the paths of the files that will be replaced. */
  replacing?: (paths: string[]) => Promise<void>;
  /** The caller's, when it tries again or goes on after a throw. */
  restart?: RestartDue;
  /** Throws to stop between two writes. */
  check?: () => void;
  emit?: Emit;
}): Promise<CardUpdateResult> {
  const { session: s, reader, load, brought, replacing, check = () => {}, emit = () => {} } = input;
  const restart = input.restart ?? createRestartDue();
  const info = await s.info();
  requireRuntime(info);
  if (!brought && (await readUpdatePhase(s, info)) === 'open')
    return { written: [], updated: [], notUpdated: [], restartDue: restart.due(), waiting: true };
  const onCard: CardFile[] = [];
  for (const entry of await listModules(s, info)) onCard.push(await readCardFile(s, reader, entry));
  const providers = [...(await listServices(s, info)), ...(await listPorts(s, info))];
  const targetOf = (deps: InstallDeps): RuntimeIdentity =>
    brought ? { version: brought.runtime, fingerprint: serviceAbi(deps), fw: info.fw_id } : deps.runtimeIdentity(info);
  const { library, failed, deps } = await load((all) => buildsWanted(onCard, reader, all, targetOf(all)));
  check();
  const target = targetOf(deps);

  const want = pathsWanted(onCard, reader, library);
  // nothing is placed (and the selection is not asked) when all is in place, in an update's own step, whose record names the paths, and while one is
  // open
  const misplaced = anyMisplaced(
    onCard.map((c) => ({ path: c.path, id: moduleId(c, reader) })),
    want,
  );
  const placement =
    misplaced && !replacing && !(brought && (await readUpdatePhase(s, info)) === 'open')
      ? await planMigration(s, reader, info, emit, want)
      : undefined;
  const moves = placement?.moves ?? [];
  const modules = placedAt(onCard, moves);
  const conflicts = new Set(placement?.conflicts.filter((c) => c.blocks).map((c) => c.id));
  let plan = planCardUpdate({ modules, providers, conflicts, library, failed, deps, reader, target });
  if (target.version === null) plan = needsTheUpdate(plan);

  // a file that LIST says is there is read back, and written again when it differs
  const lost: CardWrite[] = [];
  for (const f of plan.kept) {
    check();
    const path = moves.find((m) => m.to === f.path && !m.duplicate)?.from ?? f.path;
    if (!(await keepsBytes(s, info, { path, bytes: f.bytes }))) lost.push(f);
  }
  const writes = [...lost, ...plan.writes];

  const coming = [...writes];
  if (brought) {
    const path = SYSTEM_PACKAGE_PATH;
    const held = (await s.list(hasCap(info, 'FOLDERS') ? path : undefined)).find((e) => e.path === path);
    // a package that is on the card already is not written again
    if (held?.hash !== fileHashHex(brought.bytes))
      coming.push({ id: path, path, bytes: brought.bytes, replaces: held?.size ?? 0 });
  }
  if (coming.length) {
    const need = roomNeeded(coming);
    const { free } = await storeSpace(s, info);
    if (need > free)
      throw new Error(`Not enough card space. ${freeText(need - free)} more is necessary. Nothing was changed`);
  }

  if (placement) await applyMigration(s, info, placement, emit);
  // the lost files are damaged: there is nothing of theirs to keep
  await replacing?.(plan.writes.filter((w) => w.replaces > 0).map((w) => w.path));
  const written = await writeCardFiles({ session: s, reader, writes, check, emit, wrote: restart.set });

  if (!brought) {
    const now = new Map<string, DkEntry>([...modules, ...providers].map((e) => [e.path, e]));
    for (const w of writes) now.set(w.path, { path: w.path, size: w.bytes.length, hash: fileHashHex(w.bytes) });
    await removeUnusedServices(s, reader, info, library, emit, [...now.values()]);
    const heads = new Map(modules.map((c) => [c.path, wholeHead(c)]));
    for (const w of writes) if (!isProvider(w.path)) heads.set(w.path, w.bytes);
    const other = await runningOther(s, info, reader, {
      services: [...now.values()].filter((e) => e.path.endsWith(SERVICE_EXT)),
      modules: [...heads].flatMap(([path, head]) => (head ? [{ path, head }] : [])),
      // the files that are this Workbench's build and fit the package, after the writes
      ours: new Set([...writes, ...plan.kept].map((w) => w.path)),
    });
    if (other.services.length || other.modules.length) restart.set();
  }
  return { written, updated: plan.updated, notUpdated: plan.notUpdated, restartDue: restart.due() };
}

/** The result for a person, the same on the Firmware page, the Transfer page and `wb flash`. The restart is the caller's to say (`restartLines`). */
export function cardUpdateLines({ written, notUpdated, waiting }: CardUpdateResult): string[] {
  return [
    ...(waiting ? [OPEN_UPDATE_TEXT] : []),
    ...(written.length ? [`Card files updated: ${written.length}.`] : []),
    ...(notUpdated.length ? [`Not updated: ${notUpdated.map((n) => `${n.name} (${n.reason})`).join(', ')}.`] : []),
  ];
}
