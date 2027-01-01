// Install: upload each module (and the services and port file it needs), skip the same hash, VERIFY, and drop the unused services.
import { DkError, DkSession, fileHashHex, hasCap } from '@digi/dk-session';
import { type HeaderReader } from './header-reader.ts';
import { keyWarnings } from './fit.ts';
import {
  moduleFacts,
  resolveServices,
  tableProblem,
  type PortFile,
  type ServiceFile,
  type ServiceRefusal,
} from './services.ts';
import type { DkEntry, DkInfoFull } from '@digi/dk-session';
import type { BuiltModule, InstallDeps, Emit, InstallableModule, LibraryModule } from './transfer-types.ts';
import {
  requireRuntime,
  keepsBytes,
  putCardFile,
  uploadProgress,
  verifyStored,
  writeCardFiles,
} from '../card/apply.ts';
import { planProviders, type Wanted } from '../card/providers.ts';
import { OPEN_UPDATE_TEXT, readUpdatePhase } from '../card/kept-update.ts';
import { runningOther } from '../card/restart.ts';
import { listModules, SERVICE_EXT, listServices, listPorts } from '../card/paths.ts';
import { readStoreFile, readCardFile } from '../card/read.ts';
import { cardFile, onCardFile } from '../card/contents.ts';
import { cardHeader, matchCard, type MatchFile } from '../card/match.ts';
import { longPathOf, resolveModules } from './install-plan.ts';
import { isBuilt } from './library-module.ts';
import { planMigration, applyMigration, type Migration } from '../card/placement.ts';
import { removeUnusedServices } from '../card/unused.ts';
import { loadsName } from './loads-name.ts';
import { deviceRuntime } from './device-runtime.ts';

/**
 * Before the upload, one `{ event: 'keys', id, text }` for each key rule a module of `ids` breaks (`keyWarnings`, fit.ts: the Rust rules of `pk_keys_check`): a key twice, a key that a module
 * of the device's selection has (`selected`: file names; modules that are only on the card are not loaded together), a key the version on the card has and the new file lacks (that version is
 * read from the card, only when its hash differs from the new file's). Only a warning: the device refuses the module itself, at the
 * next boot or at a reload. A read that fails gives no warning for that file.
 */
async function warnAboutKeys(
  s: DkSession,
  reader: HeaderReader,
  modules: (InstallableModule & BuiltModule)[],
  library: LibraryModule[],
  have: Map<string, DkEntry>,
  selected: Set<string>,
  emit: Emit,
): Promise<void> {
  // the selected files of the card, matched by the id in their header
  const files: MatchFile[] = [];
  for (const entry of have.values()) {
    if (!selected.has(loadsName(entry.path))) continue;
    const file = await readCardFile(s, reader, entry).catch(() => cardFile(reader, entry, undefined));
    files.push({ path: entry.path, header: cardHeader(file) });
  }
  const loaded = [...matchCard(files, library)].flatMap(([path, match]) =>
    (match.kind === 'module' || match.kind === 'secondCopy') &&
    isBuilt(match.module) &&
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
 * The service and port files of the card to what Install and a live Load need of them (`planProviders`): a file that the card keeps (the same hash
 * in LIST, and the same bytes when it is read back) is skipped, and each written file is verified. A service that runs and was written is named in a
 * `held` event: it loads at the next restart.
 */
async function putProviders(
  s: DkSession,
  reader: HeaderReader,
  info: DkInfoFull,
  deps: InstallDeps,
  needed: { order: ServiceFile[]; port: PortFile | null },
  emit: Emit,
): Promise<void> {
  const held = [...(await listServices(s, info)), ...(await listPorts(s, info))];
  const target = deps.runtimeIdentity(info);
  const replace = (await readUpdatePhase(s, info)) !== 'open';
  const { files } = planProviders({ held, deps, needed, target, replace });
  const writes: Wanted[] = [];
  for (const f of files) {
    if (!f.listed || !(await keepsBytes(s, info, f))) {
      writes.push(f);
      continue;
    }
    emit({ event: 'upload', id: f.id, kind: 'service', path: f.path, bytes: f.bytes.length });
    emit({ event: 'skip', id: f.id, kind: 'service', reason: 'same hash on the card' });
  }
  await writeCardFiles({ session: s, reader, writes, emit });
  const services = writes.filter((f) => f.path.endsWith(SERVICE_EXT));
  if (!services.length) return;
  const card = services.map((f) => ({ path: f.path, hash: fileHashHex(f.bytes) }));
  const running = (await runningOther(s, info, reader, { services: card, modules: [] })).services;
  for (const f of services)
    if (running.includes(f.id)) emit({ event: 'held', id: f.id, kind: 'service', path: f.path });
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
  const onCard = new Map((await listModules(s, info)).map((c) => [c.path, c]));
  for (const path of paths.filter((p) => p.endsWith('.dkm'))) {
    const entry = onCard.get(path);
    // the device says that a path with no file is not there
    if (!entry) await s.header(path);
    if (!entry) continue;
    const file = await readCardFile(s, reader, entry);
    const head = onCardFile(file, {
      whole: (f) => f.head,
      damaged: () => undefined,
      foreign: () => undefined,
      unread: () => undefined,
    });
    // a file with no whole header says no needs: the runtime refuses it on its own, and the others load
    if (head) mods.push(moduleFacts(reader, path, head));
  }
  const plan = resolveServices(mods, deps.services, deps.runtimeIdentity(info), deps.runtimeServices, deps.ports);
  for (const refusal of plan.refused) emit({ event: 'refuse', refusal });
  if (plan.order.length || plan.port) await putProviders(s, reader, info, deps, plan, emit);
  return plan.refused;
}

/** Put one module at its path (not when the card keeps the same file: a `skip` event) and VERIFY it. Answers whether bytes were sent. */
async function putModule(
  s: DkSession,
  reader: HeaderReader,
  info: DkInfoFull,
  m: InstallableModule & BuiltModule,
  have: Map<string, { size: number; hash: string }>,
  emit: Emit,
): Promise<boolean> {
  const { id } = m;
  emit({ event: 'upload', id, path: m.path, bytes: m.file_size });
  const there = have.get(m.path);
  const same = !!there && there.size === m.file_size && there.hash === m.hash && (await keepsBytes(s, info, m));
  if (same) {
    emit({ event: 'skip', id, reason: 'same hash on the card' });
    // read back above: the event says so, with no second request
    if (hasCap(info, 'VERIFY')) emit({ event: 'verify', id, path: m.path, ok: true });
  } else {
    await putCardFile(s, reader, m.path, m.bytes, uploadProgress(emit, id, m.file_size));
    await verifyStored(s, info, { id, path: m.path, hash: m.hash }, emit);
  }
  return !same;
}

/**
 * For each of `ids`, in order: upload unless the card keeps the same file (the same hash in LIST and, read back, the same bytes: a `skip`
 * event), then VERIFY (the device hashes the file from a fresh read of the card; a mismatch after an upload is an error). Nothing else: the device's selection is not touched.
 *
 * With `deps` the install is service-aware: (1) each module's NEEDS are checked against the workbench's services, the port file of the device's firmware and
 * the runtime; a module that fails is named in a `refuse` event and left out, the others go on (when none is left, only the refusals are emitted); (2) the port
 * file whose FW item equals the device's `fw_id` is uploaded to `ports/<stem>.dkport` and each needed service as built to `services/<stem>.dks` (the same bytes on
 * the card are skipped) and verified, before any module is uploaded, and every other service and port file of the card is brought to the library's
 * build (`planProviders`); (3) the modules as without `deps`; (4) a `.dks` or `.dkport` on the card that no `.dkm` on the
 * card hard-needs any more is deleted (none while the needs of a file on the card are unknown).
 *
 * A module that cannot be moved to its module path while that path holds no file is left out and returned in `conflicts` (`blocks`). A stray
 * second copy elsewhere does not block it.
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
  const by = new Map(library.filter(isBuilt).map((m) => [m.id, m]));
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
      { ...deviceRuntime(info), fingerprint: null, fw: null },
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
  const conflicts = migration.conflicts.filter((c) => c.blocks && want.has(c.id));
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
  // an open update names files by path, so nothing is moved or deleted then; a module that would have to move is not uploaded beside its file
  const open = migration.moves.length > 0 && (await readUpdatePhase(s, info)) === 'open';
  if (open && migration.moves.some((m) => !m.duplicate && want.has(m.id)))
    throw new DkError({ error: `${OPEN_UPDATE_TEXT} Nothing was changed.`, kind: 'request' });
  if (!open) await applyMigration(s, info, migration, emit);
  emit({ event: 'start', device: info.port, modules: ids });
  if (deps) await putProviders(s, reader, info, deps, { order, port }, emit);
  const have = new Map((await listModules(s, info)).map((c) => [c.path, c]));
  // the modules of the device's selection (the next boot loads them together with the new file): LOADS names them by file name
  const selected = new Set(hasCap(info, 'LOADS') ? (await s.loadStates()).map((x) => x.name) : []);
  await warnAboutKeys(s, reader, going, library, have, selected, emit);
  const uploaded: string[] = [];
  const onCard: string[] = [];
  for (const m of going) {
    if (await putModule(s, reader, info, m, have, emit)) uploaded.push(m.id);
    else onCard.push(m.id);
  }
  if (deps) await removeUnusedServices(s, reader, info, library, emit);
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
