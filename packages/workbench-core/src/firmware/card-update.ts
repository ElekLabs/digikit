// The card files of an update, brought to the version of a system package: read the card, plan (card-update-plan.ts), check the room, write and verify.
// It is the step before the package is written, so a run that stops leaves the old package and the next run does the rest: a file that already has
// the bytes is not written. It reads no selection and deletes nothing. It does not know whether a flash came before it.
import { fileHashHex, hasCap, storeSpace, type DkSession } from '@digi/dk-session';
import { headerWithKeys, listModules, listPorts, listServices, requireRuntime } from '../modules/card-store.ts';
import type { HeaderReader } from '../modules/header-reader.ts';
import { uploadProgress, verifyStored } from '../modules/install.ts';
import { headerInfo } from '../modules/library-module.ts';
import type { Emit, InstallDeps, LibraryModule } from '../modules/transfer-types.ts';
import { SYSTEM_PACKAGE_PATH } from '../runtime/system-package.ts';
import { freeText } from '../transfer/transfer-core.ts';
import { planCardUpdate, roomNeeded, type CardModule, type NotUpdated } from './card-update-plan.ts';

/** The package that is brought: what the card files must fit. */
export interface BroughtPackage {
  runtime: number;
  bytes: Uint8Array;
}

/** The library of the device with `ids` built: the modules, those that did not build, and the services and port files that go with them. */
export type CardUpdateLibrary = (
  ids: string[],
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
  brought: BroughtPackage;
  /** Called before the first write with the paths of the files that will be replaced (the copy for the way back). */
  replacing?: (paths: string[]) => Promise<void>;
  /** Throws to stop between two writes. */
  check?: () => void;
  emit?: Emit;
}): Promise<CardUpdateResult> {
  const { session: s, reader, load, brought, replacing, check = () => {}, emit = () => {} } = input;
  const info = await s.info();
  requireRuntime(info);
  const modules: CardModule[] = [];
  for (const entry of await listModules(s, info))
    modules.push({ ...entry, header: await headerWithKeys(s, entry.path) });
  const providers = [...(await listServices(s, info)), ...(await listPorts(s, info))];
  const ids = [...new Set(modules.flatMap((m) => headerInfo(reader, m.header)?.name ?? []))];
  const { library, failed, deps } = await load(ids);
  check();
  const target = { version: brought.runtime, fingerprint: serviceAbi(deps), fw: info.fw_id };
  const plan = planCardUpdate({ modules, providers, library, failed, deps, reader, target });

  const held = (await s.list(hasCap(info, 'FOLDERS') ? SYSTEM_PACKAGE_PATH : undefined)).find(
    (e) => e.path === SYSTEM_PACKAGE_PATH,
  );
  const need = roomNeeded([...plan.writes, { bytes: brought.bytes, replaces: held?.size ?? 0 }]);
  const { free } = await storeSpace(s, info);
  if (need > free)
    throw new Error(`Not enough card space. ${freeText(need - free)} more is necessary. Nothing was changed`);

  await replacing?.(plan.writes.filter((w) => w.replaces > 0).map((w) => w.path));
  const written = await writeCardFiles({ session: s, writes: plan.writes, check, emit });
  return { written, updated: plan.updated, notUpdated: plan.notUpdated };
}

/** Write each file that does not have the bytes yet, in order, and verify it. Returns the paths written. An empty file is never written. */
export async function writeCardFiles(input: {
  session: DkSession;
  writes: readonly { id: string; path: string; bytes: Uint8Array }[];
  check?: () => void;
  emit?: Emit;
}): Promise<string[]> {
  const { session: s, writes, check = () => {}, emit = () => {} } = input;
  const empty = writes.find((w) => w.bytes.length === 0);
  if (empty) throw new Error(`${empty.path} has no content. No file was written.`);
  const info = await s.info();
  const written: string[] = [];
  for (const w of writes) {
    check();
    const hash = fileHashHex(w.bytes);
    const there = (await s.list(hasCap(info, 'FOLDERS') ? w.path : undefined)).find((e) => e.path === w.path);
    if (there && there.size === w.bytes.length && there.hash === hash) continue;
    emit({ event: 'upload', id: w.id, path: w.path, bytes: w.bytes.length });
    await s.put(w.path, w.bytes, uploadProgress(emit, w.id, w.bytes.length));
    await verifyStored(s, info, { id: w.id, path: w.path, hash }, emit);
    written.push(w.path);
  }
  return written;
}

/** The result for a person, the same on the Firmware page, the Transfer page and `wb flash`. */
export function cardUpdateLines({ written, notUpdated }: CardUpdateResult): string[] {
  return [
    ...(written.length ? [`Card files updated: ${written.length}.`] : []),
    ...(notUpdated.length ? [`Not updated: ${notUpdated.map((n) => `${n.name} (${n.reason})`).join(', ')}.`] : []),
  ];
}
