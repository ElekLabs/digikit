// The one step that brings the card files to the wanted state, on every route: read the card, plan (update-plan.ts), check the room, write and
// verify. A file that already has the bytes is not written, so a run that stops is completed by the next one. It reads no selection. It does not
// know whether a flash came before it.
// With a package that is brought, it is the step before that package is written, and it deletes nothing. Without one, the package on the card is
// the wanted state, and the services that no module there needs are deleted after the writes.
import { fileHashHex, hasCap, storeSpace, type DkSession } from '@digi/dk-session';
import { readCardFile } from './read.ts';
import type { CardFile } from './contents.ts';
import { listModules, listPorts, listServices } from './paths.ts';
import { keepsBytes, requireRuntime, writeCardFiles } from './apply.ts';
import type { HeaderReader } from '../modules/header-reader.ts';
import type { Emit, InstallDeps, LibraryModule } from '../modules/transfer-types.ts';
import type { RuntimeIdentity } from '../modules/services.ts';
import { SYSTEM_PACKAGE_PATH } from '../runtime/system-package.ts';
import { freeText } from '../modules/backend.ts';
import { buildsWanted, planCardUpdate, roomNeeded, type CardWrite, type NotUpdated } from './update-plan.ts';
import { removeUnusedServices } from '../modules/unused-services.ts';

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
}

/** The one service ABI of the library's services: they are built with the package. null: none states one. */
function serviceAbi(deps: InstallDeps): number | null {
  const abis = [...new Set(deps.services.map((s) => s.abi).filter((a) => a !== 0))];
  if (abis.length > 1) throw new Error('the library has services of different builds');
  return abis[0] ?? null;
}

export async function updateCardFiles(input: {
  session: DkSession;
  reader: HeaderReader;
  load: CardUpdateLibrary;
  /** Absent: nothing is brought, the package on the card is what the files must fit. */
  brought?: BroughtPackage;
  /** Called before the first write with the paths of the files that will be replaced (the copy for the way back). */
  replacing?: (paths: string[]) => Promise<void>;
  /** Throws to stop between two writes. */
  check?: () => void;
  emit?: Emit;
}): Promise<CardUpdateResult> {
  const { session: s, reader, load, brought, replacing, check = () => {}, emit = () => {} } = input;
  const info = await s.info();
  requireRuntime(info);
  const modules: CardFile[] = [];
  for (const entry of await listModules(s, info)) modules.push(await readCardFile(s, reader, entry));
  const providers = [...(await listServices(s, info)), ...(await listPorts(s, info))];
  const targetOf = (deps: InstallDeps): RuntimeIdentity =>
    brought ? { version: brought.runtime, fingerprint: serviceAbi(deps), fw: info.fw_id } : deps.runtimeIdentity(info);
  const { library, failed, deps } = await load((deps) => buildsWanted(modules, reader, deps, targetOf(deps)));
  check();
  const target = targetOf(deps);
  // no package to ask: nothing says what would fit, so nothing is written
  const plan =
    target.version === null
      ? { writes: [], kept: [], updated: [], notUpdated: [] }
      : planCardUpdate({ modules, providers, library, failed, deps, reader, target });

  // a file that LIST says is there is read back, and written again when it differs
  const lost: CardWrite[] = [];
  for (const f of plan.kept) {
    check();
    if (!(await keepsBytes(s, info, f))) lost.push(f);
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

  // the lost files are damaged: there is nothing of theirs to keep
  await replacing?.(plan.writes.filter((w) => w.replaces > 0).map((w) => w.path));
  const written = await writeCardFiles({ session: s, reader, writes, check, emit });
  if (!brought) await removeUnusedServices(s, reader, info, library, emit);
  return { written, updated: plan.updated, notUpdated: plan.notUpdated };
}

/** The result for a person, the same on the Firmware page, the Transfer page and `wb flash`. */
export function cardUpdateLines({ written, notUpdated }: CardUpdateResult): string[] {
  return [
    ...(written.length ? [`Card files updated: ${written.length}.`] : []),
    ...(notUpdated.length ? [`Not updated: ${notUpdated.map((n) => `${n.name} (${n.reason})`).join(', ')}.`] : []),
  ];
}
