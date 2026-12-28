// Install: upload each module (and the services and port file it needs), skip the same hash, VERIFY, and drop the unused services.
import { DkError, DkSession, fileHashHex, hasCap } from '@digi/dk-session';
import { type HeaderReader } from './header-reader.ts';
import { keyWarnings } from './fit.ts';
import {
  moduleFacts,
  nameHash,
  resolveServices,
  tableProblem,
  type Need,
  type PortFile,
  type ServiceFile,
  type ServiceRefusal,
} from './services.ts';
import type { DkInfoFull, DkService } from '@digi/dk-session';
import type { InstallDeps, Emit, InstallableModule, LibraryModule } from './transfer-types.ts';
import {
  requireRuntime,
  listModules,
  SERVICE_EXT,
  servicePath,
  listServices,
  listPorts,
  readStoreFile,
  headerWithKeys,
} from './card-store.ts';
import { cardHeader, matchCard, type CardFile } from './match-card.ts';
import { longPathOf, resolveModules } from './install-plan.ts';
import { planMigration, applyMigration, type Migration } from './migration.ts';
import { cardFacts } from './card-facts.ts';
import { systemPackageReads } from '../runtime/system-package.ts';
import { loadsName } from './loads-name.ts';

/** The most `progress` events one file's upload emits, plus the one at 100 %. */
export const PROGRESS_EVENTS = 10;

/** The progress callback of one file's upload: emits `progress` when a tenth of the file went since the last event, and at 100 %. */
export function uploadProgress(
  emit: Emit,
  id: string,
  total: number,
  kind?: 'service',
): (sent: number, size: number) => void {
  let last = 0;
  const step = Math.max(1, Math.floor(total / PROGRESS_EVENTS));
  return (sent, size) => {
    if (sent >= size || sent - last >= step) {
      last = sent;
      emit({ event: 'progress', id, sent, bytes: size, ...(kind ? { kind } : {}) });
    }
  };
}

/**
 * Before the upload, one `{ event: 'keys', id, text }` for each key rule a module of `ids` breaks (`keyWarnings`, fit.ts: the Rust rules of `pk_keys_check`): a key twice, a key that a module
 * of the device's selection has (`selected`: file names; modules that are only on the card are not loaded together), a key the version on the card has and the new file lacks (that version is
 * read from the card, only when its hash differs from the new file's). Only a warning: the device refuses the module itself, at the
 * next boot or at a reload. A read that fails gives no warning for that file.
 */
async function warnAboutKeys(
  s: DkSession,
  reader: HeaderReader,
  modules: InstallableModule[],
  library: LibraryModule[],
  have: Map<string, { path: string; size: number; hash: string }>,
  selected: Set<string>,
  emit: Emit,
): Promise<void> {
  // the selected files of the card, matched by the id in their header
  const files: CardFile[] = [];
  for (const { path } of have.values()) {
    if (!selected.has(loadsName(path))) continue;
    const bytes = await headerWithKeys(s, path).catch(() => null);
    files.push({ path, header: cardHeader(reader, bytes) });
  }
  const loaded = [...matchCard(files, library)].flatMap(([path, match]) =>
    (match.kind === 'module' || match.kind === 'secondCopy') &&
    have.get(path)?.hash === match.module.hash &&
    have.get(path)?.size === match.module.file_size
      ? [match.module]
      : [],
  );
  for (const m of modules) {
    const { id } = m;
    const others = loaded.filter((o) => o.id !== m.id).map((o) => ({ name: o.label, bytes: o.bytes }));
    const there = have.get(m.path);
    let old: Uint8Array | undefined;
    if (there && !(there.size === m.file_size && there.hash === m.hash)) {
      try {
        old = await readStoreFile(s, m.path);
      } catch {
        old = undefined;
      }
    }
    for (const text of keyWarnings(m.label, m.bytes, others, old)) emit({ event: 'keys', id, text });
  }
}

/**
 * The services that run now, by the hash of their name: the runtime's own list (MODULES with the services flag), needed by a loaded module or not. Empty when the runtime does
 * not list services (a host then cannot tell, and treats none as running), or runs without its system package (nothing is loaded then).
 */
async function runningServices(s: DkSession, info: DkInfoFull): Promise<Map<number, DkService>> {
  const loaded = await systemPackageReads(info).command('MODULES', () => s.loaded());
  return new Map((loaded?.services ?? []).map((svc) => [nameHash(svc.name), svc]));
}

/**
 * The port file first (the services resolve their firmware names from it), then each service in `order`, to their card paths: the same bytes on the card are skipped, and each
 * file is verified when the runtime can. A service that runs now (`runningServices`) is not uploaded: the running copy serves, and when the
 * workbench's file differs from the one it was loaded from a `held` event says it takes effect at the next reload of that service.
 */
async function uploadProviders(
  s: DkSession,
  info: DkInfoFull,
  order: ServiceFile[],
  port: PortFile | null,
  emit: Emit,
): Promise<void> {
  const files: { id: string; path: string; bytes: Uint8Array }[] = [
    ...(port ? [{ id: port.stem, path: port.path, bytes: port.bytes }] : []),
    ...order.map((f) => ({ id: f.stem, path: servicePath(f.stem), bytes: f.bytes })),
  ];
  const canVerify = hasCap(info, 'VERIFY');
  const onCard = new Map([...(await listServices(s, info)), ...(await listPorts(s, info))].map((c) => [c.path, c]));
  let running: Map<number, DkService> | undefined;
  for (const f of files) {
    const hash = fileHashHex(f.bytes);
    const there = onCard.get(f.path);
    if (there && there.size === f.bytes.length && there.hash === hash) {
      // the card's LIST holds the hash of the file it keeps: nothing to send and nothing to verify
      emit({ event: 'upload', id: f.id, kind: 'service', path: f.path, bytes: f.bytes.length });
      emit({ event: 'skip', id: f.id, kind: 'service', reason: 'same hash on the card' });
      continue;
    }
    if (f.path.endsWith(SERVICE_EXT)) {
      running ??= await runningServices(s, info);
      const live = running.get(nameHash(f.id));
      if (live) {
        if (hash.startsWith(live.hash))
          emit({ event: 'skip', id: f.id, kind: 'service', reason: 'running the same file' });
        else emit({ event: 'held', id: f.id, kind: 'service', path: f.path });
        continue;
      }
    }
    emit({ event: 'upload', id: f.id, kind: 'service', path: f.path, bytes: f.bytes.length });
    await s.put(f.path, f.bytes, uploadProgress(emit, f.id, f.bytes.length, 'service'));
    if (canVerify) {
      const got = await s.verify(f.path);
      const ok = got === hash;
      emit({ event: 'verify', id: f.id, kind: 'service', path: f.path, ok });
      if (!ok)
        throw new DkError({
          error: `${f.path}: the device reads back hash ${got.slice(0, 8)}, expected ${hash.slice(0, 8)}: the card did not keep the file`,
          kind: 'verify',
        });
    }
  }
}

/**
 * The services and the port file that the modules on the card at `paths` need, put on the card before a live Load when the card lacks them (from the services of `deps`). A module whose
 * needs cannot be met by the workbench's services is named in a `refuse` event and left to the runtime's own refusal; nothing else is touched. Returns the refusals.
 */
export async function ensureNeededServices(
  s: DkSession,
  reader: HeaderReader,
  paths: string[],
  deps: InstallDeps,
  emit: Emit = () => {},
): Promise<ServiceRefusal[]> {
  const info = await s.info();
  const mods = [];
  for (const path of paths.filter((p) => p.endsWith('.dkm'))) {
    const bytes = await readStoreFile(s, path);
    mods.push(moduleFacts(reader, path, bytes));
  }
  const plan = resolveServices(mods, deps.services, deps.runtimeIdentity(info), deps.runtimeServices, deps.ports);
  for (const refusal of plan.refused) emit({ event: 'refuse', refusal });
  if (plan.order.length || plan.port) await uploadProviders(s, info, plan.order, plan.port, emit);
  return plan.refused;
}

/** Put one module at its path (not when the card has the same file hash: a `skip` event) and VERIFY it. Answers whether bytes were sent. */
async function putModule(
  s: DkSession,
  info: DkInfoFull,
  m: InstallableModule,
  have: Map<string, { size: number; hash: string }>,
  emit: Emit,
): Promise<boolean> {
  const { id } = m;
  emit({ event: 'upload', id, path: m.path, bytes: m.file_size });
  const there = have.get(m.path);
  const same = !!there && there.size === m.file_size && there.hash === m.hash;
  if (same) emit({ event: 'skip', id, reason: 'same hash on the card' });
  else await s.put(m.path, m.bytes, uploadProgress(emit, id, m.file_size));
  if (hasCap(info, 'VERIFY')) {
    const got = await s.verify(m.path);
    const ok = got === m.hash;
    emit({ event: 'verify', id, path: m.path, ok });
    if (!ok)
      throw new DkError({
        error: `${m.path}: the device reads back hash ${got.slice(0, 8)}, expected ${m.hash.slice(0, 8)}: the card did not keep the file`,
        kind: 'verify',
      });
  }
  return !same;
}

/**
 * New builds over module files that the card holds at the same path, with the services and port file they need. Nothing else is written: no file is
 * added, moved or deleted and the selection is not read or written, so it also works while the runtime runs without its system package. A module the
 * service check refuses, or whose path is not on the card, keeps its file. `check` throws to stop between two writes. Answers the ids that were put.
 */
export async function replaceInPlace(
  s: DkSession,
  reader: HeaderReader,
  builds: { ids: string[]; library: LibraryModule[]; deps: InstallDeps | undefined },
  emit: Emit,
  check: () => void,
): Promise<string[]> {
  const { ids, library, deps } = builds;
  const info = await s.info();
  requireRuntime(info);
  const by = new Map(library.map((m) => [m.id, m]));
  const have = new Map((await listModules(s, info)).map((c) => [c.path, c]));
  let going = ids.flatMap((id) => {
    const m = by.get(id);
    return m && m.group !== null && have.has(m.path) ? [m] : [];
  });
  if (deps && going.length) {
    const plan = resolveModules(
      reader,
      going.map((m) => m.id),
      by,
      deps,
      deps.runtimeIdentity(info),
    );
    for (const refusal of plan.refused) emit({ event: 'refuse', refusal });
    going = going.filter((m) => !plan.refused.some((r) => r.module === m.id));
    check();
    if (going.length && (plan.order.length || plan.port)) await uploadProviders(s, info, plan.order, plan.port, emit);
  }
  for (const m of going) {
    check();
    await putModule(s, info, m, have, emit);
  }
  return going.map((m) => m.id);
}

/**
 * For each of `ids`, in order: upload unless the card has the same file hash (a `skip` event), then VERIFY (the device hashes the file from a
 * fresh read of the card; a mismatch is an error). Nothing else: the device's selection is not touched.
 *
 * With `deps` the install is service-aware: (1) each module's NEEDS are checked against the workbench's services, the port file of the device's firmware and
 * the runtime; a module that fails is named in a `refuse` event and left out, the others go on (when none is left, only the refusals are emitted); (2) the port
 * file whose FW item equals the device's `fw_id` is uploaded to `ports/<stem>.dkport` and each needed service as built to `services/<stem>.dks` (the same bytes on
 * the card are skipped) and verified, before any module is uploaded; (3) the modules as without `deps`; (4) a `.dks` or `.dkport` on the card that no `.dkm` on the
 * card hard-needs any more is deleted (none while the needs of a file on the card are unknown).
 *
 * A module whose module path holds another file is left out and returned in `conflicts`.
 */
export async function install(
  s: DkSession,
  reader: HeaderReader,
  ids: string[],
  library: LibraryModule[],
  emit: Emit = () => {},
  deps?: InstallDeps,
): Promise<{
  uploaded: string[];
  onCard: string[];
  selected: string[];
  restarted: false;
  refused?: ServiceRefusal[];
  conflicts?: Migration['conflicts'];
}> {
  const info = await s.info();
  requireRuntime(info);
  const by = new Map(library.map((m) => [m.id, m]));
  const missing = ids.filter((i) => !by.has(i));
  if (missing.length)
    throw new DkError({
      error: `not a run-time module that packs for this device: ${missing.join(', ')}`,
      kind: 'request',
    });
  const longId = longPathOf(ids, by);
  if (longId) throw new DkError({ error: longId.path_error!, kind: 'request' });
  // every module is checked before the card is written: a refused one changes nothing on it
  let order: ServiceFile[] = [];
  let port: PortFile | null = null;
  let refused: ServiceRefusal[] = [];
  if (deps) {
    const plan = resolveModules(reader, ids, by, deps, deps.runtimeIdentity(info));
    refused = plan.refused;
    order = plan.order;
    port = plan.port;
  } else {
    // without the workbench's services no need is looked at: only a module of unknown type is refused
    refused = resolveServices(
      ids.map((id) => {
        const m = by.get(id)!;
        const problem = m.group === null ? (tableProblem(reader, m.bytes) ?? 'no header table') : null;
        return { id, needs: [], tableProblem: problem };
      }),
      [],
      { version: info.runtime, fingerprint: null, fw: null },
      new Set(),
    ).refused;
  }
  for (const refusal of refused) emit({ event: 'refuse', refusal });
  const bad = new Set(refused.map((r) => r.module));
  let going = ids.flatMap((id) => {
    const m = by.get(id)!;
    return bad.has(id) || m.group === null ? [] : [m];
  });
  ids = going.map((m) => m.id);
  if (ids.length === 0) return { uploaded: [], onCard: [], selected: [], restarted: false, refused };
  // the files of the card to their module paths (the old flat layout, a module in the wrong folder): no second copy of a module is uploaded
  const want = new Map(going.map((m) => [m.id, m.path]));
  const migration = await planMigration(s, reader, info, emit, want);
  const conflicts = migration.conflicts.filter((c) => want.has(c.id));
  if (conflicts.length) {
    const taken = new Set(conflicts.map((c) => c.id));
    going = going.filter((m) => !taken.has(m.id));
    ids = going.map((m) => m.id);
    if (ids.length === 0)
      return {
        uploaded: [],
        onCard: [],
        selected: [],
        restarted: false,
        ...(deps || refused.length ? { refused } : {}),
        conflicts,
      };
    // the services and the port file of the modules that are left
    if (deps) ({ order, port } = resolveModules(reader, ids, by, deps, deps.runtimeIdentity(info)));
  }
  await applyMigration(s, info, migration, emit);
  emit({ event: 'start', device: info.port, modules: ids });
  if (deps && (order.length || port)) await uploadProviders(s, info, order, port, emit);
  const have = new Map((await listModules(s, info)).map((c) => [c.path, c]));
  // the modules of the device's selection (the next boot loads them together with the new file): LOADS names them by file name
  const selected = new Set(hasCap(info, 'LOADS') ? (await s.loadStates()).map((x) => x.name) : []);
  await warnAboutKeys(s, reader, going, library, have, selected, emit);
  const uploaded: string[] = [];
  const onCard: string[] = [];
  for (const m of going) {
    if (await putModule(s, info, m, have, emit)) uploaded.push(m.id);
    else onCard.push(m.id);
  }
  if (deps && canReadHeaders(info)) await removeUnusedServices(s, reader, info, library, emit);
  emit({ event: 'done', restarted: false, selected: [] });
  return {
    uploaded,
    onCard,
    selected: [],
    restarted: false,
    ...(deps || refused.length ? { refused } : {}),
    ...(conflicts.length ? { conflicts } : {}),
  };
}

/**
 * The Flash job's share (`firmware-state.ts`, after the runtime answers): each `.dks` and `.dkport` on the card that the workbench has a file for is replaced when the card holds other bytes
 * (a flashed runtime can carry another service ABI). A file the workbench has none for stays; a failed upload or verify stops the run.
 * Then each `.dks` and `.dkport` that no module on the card needs is deleted. Returns the paths replaced.
 */
export async function refreshServices(
  s: DkSession,
  reader: HeaderReader,
  deps: InstallDeps,
  library: LibraryModule[],
  emit: Emit = () => {},
): Promise<string[]> {
  const info = await s.info();
  requireRuntime(info);
  const mine = new Map<string, { id: string; bytes: Uint8Array }>([
    ...deps.services.map((f) => [servicePath(f.stem), { id: f.stem, bytes: f.bytes }] as const),
    ...deps.ports.map((f) => [f.path, { id: f.stem, bytes: f.bytes }] as const),
  ]);
  const replaced: string[] = [];
  for (const c of [...(await listServices(s, info)), ...(await listPorts(s, info))]) {
    const f = mine.get(c.path);
    if (!f) continue;
    const bytes = f.bytes;
    const hash = fileHashHex(bytes);
    if (c.size === bytes.length && c.hash === hash) continue;
    emit({ event: 'upload', id: f.id, kind: 'service', path: c.path, bytes: bytes.length });
    await s.put(c.path, bytes, uploadProgress(emit, f.id, bytes.length, 'service'));
    if (hasCap(info, 'VERIFY')) {
      const got = await s.verify(c.path);
      emit({ event: 'verify', id: f.id, kind: 'service', path: c.path, ok: got === hash });
      if (got !== hash)
        throw new DkError({
          error: `${c.path}: the device reads back hash ${got.slice(0, 8)}, expected ${hash.slice(0, 8)}: the card did not keep the file`,
          kind: 'verify',
        });
    }
    replaced.push(c.path);
  }
  // and the stale ones go: no module on the card needs them
  if (canReadHeaders(info)) await removeUnusedServices(s, reader, info, library, emit);
  return replaced;
}

/** A `.dks` or `.dkport` that no `.dkm` on the card hard-needs (directly or through another service) is not wanted any more: delete it. Nothing is deleted while the needs of a file are unknown. */
async function removeUnusedServices(
  s: DkSession,
  reader: HeaderReader,
  info: DkInfoFull,
  library: LibraryModule[],
  emit: Emit,
): Promise<void> {
  const card = [...(await listModules(s, info)), ...(await listServices(s, info)), ...(await listPorts(s, info))];
  const facts = await cardFacts(s, reader, card, library);
  const wanted = neededHashes(facts.needs, facts.provides);
  for (const c of facts.unknown.length ? [] : card) {
    const hash = facts.provides[c.path];
    if (hash === undefined || wanted.has(hash)) continue;
    emit({ event: 'delete', path: c.path, why: 'unused-service' });
    await s.delete(c.path);
  }
}

/** Whether the device answers READ (the headers of its card files can be read). */
const canReadHeaders = (info: DkInfoFull): boolean => hasCap(info, 'READ');

/** The service name hashes the files on the card hard-need: those of the `.dkm` files, and of the `.dks` files they need, and so on. */
function neededHashes(needs: { path: string; needs: Need[] }[], provides: Record<string, number>): Set<number> {
  const wanted = new Set<number>();
  const byHash = new Map(Object.entries(provides).map(([path, hash]) => [hash, path]));
  const queue = needs.filter((n) => n.path.endsWith('.dkm')).flatMap((n) => n.needs);
  while (queue.length) {
    const n = queue.pop()!;
    if (!n.hard || wanted.has(n.hash32)) continue;
    wanted.add(n.hash32);
    const path = byHash.get(n.hash32);
    if (path) queue.push(...(needs.find((x) => x.path === path)?.needs ?? []));
  }
  return wanted;
}
