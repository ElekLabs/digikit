// The merged view for the device behind a session: reads the card, the loaded modules and CAPACITY, then merges.
import { DkError, DkSession, fmtVersion, hasCap, storeFree } from '@digi/dk-session';
import { type HeaderReader } from './header-reader.ts';
import { systemPackageReads } from '../runtime/system-package.ts';
import { usageOf } from '../target-ops/store.ts';
import { type ServiceRefusal } from './services.ts';
import type { DkInfoFull, DkModule } from '@digi/dk-session';
import { checkModules, needsOfManifest, serviceRefusalOf, type CompatibilityTarget } from '../library/compatibility.ts';
import type { TransferView, InstallDeps, LibraryModule } from './transfer-types.ts';
import { type ServiceView, mergeView } from './transfer-view.ts';
import { requireRuntime, listModules, listServices, listPorts, headerWithKeys } from './card-store.ts';
import { cardFacts } from './card-facts.ts';

export async function readLoadedModules(
  s: DkSession,
  info: DkInfoFull,
  pkg = systemPackageReads(info),
): Promise<DkModule[]> {
  const modules = (await pkg.command('MODULES', () => s.modules())) ?? [];
  if (hasCap(info, 'MODULE_UI')) return modules;
  return modules.map(({ uiInstance: _reserved, ...module }) => module);
}

/** The merged view for the device behind `s`. READ supplies installed dependency data. With `deps` the library rows list the services they need and any install refusal. */
export async function buildView(
  s: DkSession,
  reader: HeaderReader,
  library: LibraryModule[],
  deps?: InstallDeps,
  options: {
    info?: DkInfoFull;
    readLoaded?: typeof readLoadedModules;
    showModules?: (view: TransferView) => void;
  } = {},
): Promise<TransferView> {
  const info = options.info ?? (await s.info());
  requireRuntime(info);
  // one LIST of the whole store per read: the folders and the usage are cut from it
  const everything = await s.list();
  const modules = await listModules(s, info, everything);
  const pkg = systemPackageReads(info);
  const readLoaded = options.readLoaded ?? readLoadedModules;
  let loaded = (await readLoaded(s, info, pkg)).map((m) => m.name);
  const identity = { device: info.port, runtime: fmtVersion(info.runtime) };
  options.showModules?.({
    ...identity,
    loaded,
    free_bytes: storeFree(info, null).free,
    capacity: null,
    ...(pkg.coreOnly ? { coreOnly: true } : {}),
    ...mergeView(reader, library, modules, loaded, null, {}),
  });
  const card = [...modules, ...(await listServices(s, info, everything)), ...(await listPorts(s, info, everything))];
  const capacity = await pkg.command('POOLS', () => s.capacity());
  const states = (await pkg.command('LOADS', () => s.loadStates())) ?? [];
  const cap = pkg.coreOnly ? null : (capacity ?? null);
  // If the package disappeared after MODULES, clear the inventory without sending another package command.
  if (pkg.coreOnly && loaded.length > 0) {
    await readLoaded(s, info, pkg);
    loaded = [];
  }
  const mine = new Set(library.map((m) => m.path));
  const headers: Record<string, Uint8Array | null> = {};
  if (hasCap(info, 'READ')) {
    for (const c of card) {
      if (mine.has(c.path)) continue;
      headers[c.path] = await headerWithKeys(s, c.path).catch((e) => {
        if (e instanceof DkError && e.kind === 'device') return null;
        throw e;
      });
    }
  }
  let sv: ServiceView | undefined;
  let incompleteCardNeeds = false;
  let refused: ServiceRefusal[] = [];
  if (deps || hasCap(info, 'READ')) {
    const files: ServiceView['services'] = (deps?.services ?? []).map((file) => ({
      file,
      needs: deps?.needsOf?.(file.bytes),
    }));
    const facts = hasCap(info, 'READ')
      ? await cardFacts(s, reader, card, library, headers)
      : { needs: [], provides: {}, portFw: {}, unread: 0 };
    incompleteCardNeeds = facts.unread > 0;
    sv = {
      services: files,
      card: facts.needs,
      provides: facts.provides,
      portFw: facts.portFw,
      deviceFw: deps ? deps.runtimeIdentity(info).fw : info.fw_id,
      runtimeServices: deps?.runtimeServices,
    };
  }
  // the model decides what each library module may do on this target (library/compatibility.ts)
  let checked = library;
  if (deps) {
    const target: CompatibilityTarget = {
      identity: deps.runtimeIdentity(info),
      services: deps.services,
      ports: deps.ports,
      runtimeServices: deps.runtimeServices,
    };
    const compat = checkModules(
      reader,
      library.map((m) =>
        m.uncompiled ? { id: m.id, needs: needsOfManifest(m.uncompiled.needs) } : { id: m.id, bytes: m.bytes },
      ),
      target,
    );
    checked = library.map((m) => ({ ...m, compatibility: compat.get(m.id) }));
    refused = checked.flatMap((m) => serviceRefusalOf(m.compatibility) ?? []);
  }
  const merged = mergeView(reader, checked, card, loaded, cap, headers, states, sv, info.runtime);
  const usage = usageOf(everything, storeFree(info, cap));
  return {
    ...identity,
    loaded,
    free_bytes: storeFree(info, cap).free,
    capacity: cap,
    usage,
    ...(pkg.coreOnly ? { coreOnly: true } : {}),
    ...merged,
    ...(incompleteCardNeeds ? { incomplete_card_needs: true } : {}),
    ...(deps ? { refusals: refused } : {}),
  };
}
