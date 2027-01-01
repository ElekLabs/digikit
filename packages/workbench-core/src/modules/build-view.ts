// The merged view: a pure function of what the device holds, what the library holds and the header reader. Either side, or the reader, may be unknown.
import { planCardUpdate } from '../card/update-plan.ts';
import { cardFile } from '../card/contents.ts';
import { cardReplaces } from './stale-modules.ts';
import { fmtVersion, hasCap, storeFree } from '@digi/dk-session';
import { type HeaderReader } from './header-reader.ts';
import { deviceRuntime } from './device-runtime.ts';
import { usageOf } from '../target-ops/store.ts';
import { type ServiceRefusal } from './services.ts';
import { loadedClaims } from './holders.ts';
import { checkModules, needsOfManifest, serviceRefusalOf, type CompatibilityTarget } from '../library/compatibility.ts';
import type { TransferRow, TransferView, InstallDeps, LibraryModule } from './transfer-types.ts';
import { type ServiceView, mergeView } from './transfer-view.ts';
import { leafName, isProvider } from '../card/paths.ts';
import { factsOf } from './card-facts.ts';
import type { DeviceListing } from './device-listing.ts';

/** The library side for one device: its modules, and its services and ports when it has any. */
export interface LibraryListing {
  device: string;
  modules: LibraryModule[];
  deps?: InstallDeps;
}

/** The card files by name and size alone: without a reader nothing is known of their headers. */
const unreadRows = (device: DeviceListing): TransferRow[] =>
  device.card.map((c) => ({
    id: null,
    card_path: c.path,
    name: leafName(c.path),
    group: null,
    test: false,
    version: null,
    file_size: c.size,
    on_card: 'yes',
    loaded: false,
    unread: true,
  }));

/** With `deps` the library rows list the services they need and any install refusal. Without a device the library shows alone; without a reader
 * the library cannot be decoded, so only the device's names and sizes show. */
export function combineView(
  device: DeviceListing | null,
  library: LibraryListing | null,
  reader: HeaderReader | null,
): TransferView {
  if (!device) {
    return {
      device: library?.device ?? '',
      runtime: '',
      free_bytes: 0,
      loaded: [],
      capacity: null,
      ...(library && reader
        ? mergeView(reader, library.modules, [], [], null, {})
        : { library_unknown: true, modules: [], card_only: [] }),
    };
  }
  const { info, card, loaded, capacity: cap, headers, states, everything } = device;
  const { version } = deviceRuntime(info);
  const identity = {
    device: info.port,
    runtime: version === null ? 'package unknown' : fmtVersion(version),
    loaded,
    free_bytes: storeFree(info, cap).free,
    capacity: cap,
    usage: usageOf(everything, storeFree(info, cap)),
    ...(device.coreOnly ? { coreOnly: true } : {}),
    ...(device.error ? { read_error: device.error.message } : {}),
  };
  if (!reader)
    return { ...identity, library_unknown: true, facts_pending: true, modules: [], card_only: unreadRows(device) };
  const own = library?.device === info.port ? library : null;
  const modules = own?.modules ?? [];
  const deps = own?.deps;
  let sv: ServiceView | undefined;
  let incompleteCardNeeds = false;
  let refused: ServiceRefusal[] = [];
  if (deps || hasCap(info, 'READ')) {
    const files: ServiceView['services'] = (deps?.services ?? []).map((file) => ({
      file,
      needs: deps?.needsOf?.(file.bytes),
    }));
    const facts = hasCap(info, 'READ')
      ? factsOf(reader, card, modules, headers)
      : { needs: [], provides: {}, portFw: {}, unknown: [] };
    incompleteCardNeeds = facts.unknown.length > 0;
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
  let checked = modules;
  if (deps) {
    const target: CompatibilityTarget = {
      identity: deps.runtimeIdentity(info),
      services: deps.services,
      ports: deps.ports,
      runtimeServices: deps.runtimeServices,
    };
    const compat = checkModules(
      reader,
      modules.map((m) =>
        m.uncompiled ? { id: m.id, needs: needsOfManifest(m.uncompiled.needs) } : { id: m.id, bytes: m.bytes },
      ),
      target,
    );
    checked = modules.map((m) => ({ ...m, compatibility: compat.get(m.id) }));
    refused = checked.flatMap((m) => serviceRefusalOf(m.compatibility) ?? []);
  }
  const pending = hasCap(info, 'READ') && card.some((c) => headers[c.path] === undefined);
  const held = loadedClaims(reader, loaded, device.versions ?? {}, card, headers, modules);
  const merged = mergeView(
    reader,
    checked,
    card,
    loaded,
    cap,
    headers,
    states,
    sv,
    version ?? undefined,
    held,
    device.installed,
  );
  // what the card step would write: its own plan (card/update-plan.ts). A package that cannot say what it is gets nothing.
  let replaces: TransferView['replaces'];
  const target = deps?.runtimeIdentity(info);
  if (deps && target && target.version !== null && !pending) {
    const files = card.map((c) => cardFile(reader, c, headers[c.path]));
    const damaged = new Set(files.flatMap((f) => (f.state === 'damaged' ? [f.path] : [])));
    const plan = planCardUpdate({
      modules: files.filter((f) => f.path.endsWith('.dkm')),
      providers: card.filter((c) => isProvider(c.path)),
      library: checked,
      failed: [],
      deps,
      reader,
      target,
    });
    // the step also writes a file that LIST says is current when it cannot read it back
    const lost = plan.kept.filter((w) => damaged.has(w.path));
    replaces = cardReplaces({ ...plan, writes: [...lost, ...plan.writes] }, checked, merged.modules);
  }
  return {
    ...identity,
    ...merged,
    held,
    // without the library no card file is said to be missing from it
    ...(own
      ? {}
      : { library_unknown: true, card_only: merged.card_only.map(({ not_in_library: _claim, ...row }) => row) }),
    ...(pending ? { facts_pending: true } : {}),
    ...(incompleteCardNeeds ? { incomplete_card_needs: true } : {}),
    ...(deps ? { refusals: refused } : {}),
    ...(replaces ? { replaces } : {}),
  };
}
