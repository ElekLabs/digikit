// The files of a card that the Provisioner would install after a boot, worked out on the host before there is a boot: the system package, the port file and
// the services the ticked modules need, the modules, and the selection that enables them. The plan of WHAT to install is the Provisioner's own
// (`ProvisionPlan`: a package step or none, the defaults or none) and the same rules the after-boot install applies (`resolveModules`, `longPathOf`,
// `requireBuilt`, `selectionPaths`); only the writer differs: the after-boot install puts these files over the runtime's protocol, the desktop host reads
// them from its own store (`cardRequest` names where) and the card build (`build_card`) encodes them into the module store.
import type { HeaderReader } from '../modules/header-reader.ts';
import { servicePath } from '../modules/card-store.ts';
import { longPathOf, refusedText, resolveModules } from '../modules/install-plan.ts';
import type { RuntimeIdentity } from '../modules/services.ts';
import type { InstallDeps, LibraryModule } from '../modules/transfer-types.ts';
import { SYSTEM_PACKAGE_PATH } from '../runtime/system-package.ts';
import type { SystemPackage } from '../runtime/activate-system-package.ts';
import { DefaultModuleError, requireBuilt, selectionPaths } from './default-modules-core.ts';
import type { ModuleInstaller } from './module-installer.ts';
import type { ProvisionPlan } from './provisioner.ts';

/** Where the host reads a store file: the checkout's built system package, or a file of the device's library folder (`lib_read`). */
export type StoreSource = { kind: 'package' } | { kind: 'library'; device: string; file: string };

/** A file of the card's module store: its store path (`modules/<kind>/<author>-<name>.dkm`), where the host reads it, and the bytes the page holds of it. */
export interface StoreFile {
  path: string;
  from: StoreSource;
  bytes: Uint8Array;
}

/** What goes on the card: the store files in the order the after-boot install puts them, and the selection (store paths in load order). */
export interface CardPlan {
  files: StoreFile[];
  selection: string[];
}

/** What the plan needs of the host: the modules as built for the device and what resolves their services. `identity` is the runtime the card will boot. */
export interface CardInputs {
  library: LibraryModule[];
  /** The ids of `library` that did not build, with the reason (`DefaultOps.build`'s answer). */
  failures: Record<string, string>;
  deps: InstallDeps;
  reader: HeaderReader;
  identity: RuntimeIdentity;
  /** The ids the card has loaded before the install: none on a fresh card, where nothing has run (the after-boot install asks the runtime). */
  loaded: string[];
}

const libraryFile = (device: string, file: string): StoreSource => ({ kind: 'library', device, file });
const baseName = (path: string): string => path.split('/').pop() ?? path;

/**
 * The card of `plan` for the runtime of `inputs.identity`. A failure names the module, as the after-boot install does.
 */
export async function planCard(
  plan: Pick<ProvisionPlan, 'device' | 'systemPackage' | 'defaults'>,
  installer: Pick<ModuleInstaller, 'ticked'>,
  inputs: CardInputs,
): Promise<CardPlan> {
  const files: StoreFile[] = [];
  if (plan.systemPackage)
    files.push({
      path: SYSTEM_PACKAGE_PATH,
      from: { kind: 'package' },
      bytes: await readPackage(plan.systemPackage.read),
    });
  const ids = plan.defaults ? installer.ticked(plan.device) : [];
  if (ids.length === 0) return { files, selection: [] };
  const { library, failures, deps, reader, identity, loaded } = inputs;
  const by = new Map(library.map((m) => [m.id, m]));
  requireBuilt(ids, failures, (id) => by.get(id)?.path);
  const longId = longPathOf(ids, by);
  if (longId) throw new DefaultModuleError(longId.id, longId.path_error!);
  const resolved = resolveModules(reader, ids, by, deps, identity);
  const refusal = resolved.refused[0];
  if (refusal) throw new DefaultModuleError(refusal.module, refusedText(refusal));
  if (resolved.port)
    files.push({
      path: resolved.port.path,
      from: libraryFile(plan.device, baseName(resolved.port.path)),
      bytes: resolved.port.bytes,
    });
  for (const s of resolved.order)
    files.push({ path: servicePath(s.stem), from: libraryFile(plan.device, baseName(s.path)), bytes: s.bytes });
  for (const id of ids) {
    const m = by.get(id)!;
    files.push({ path: m.path, from: libraryFile(plan.device, m.entry ?? m.path), bytes: m.bytes });
  }
  return { files, selection: selectionPaths(loaded, ids, (id) => by.get(id)?.path, ids[0]!) };
}

const readPackage = async (read: () => Promise<SystemPackage>): Promise<Uint8Array> => (await read()).bytes;

/** The plan as the host takes it (`workspace_create`'s `prepared`): the store paths, where to read each, and the selection. No bytes cross the IPC. */
export interface CardRequest {
  files: { path: string; from: StoreSource }[];
  selection: string[];
}

export const cardRequest = (plan: CardPlan): CardRequest => ({
  files: plan.files.map(({ path, from }) => ({ path, from })),
  selection: plan.selection,
});
