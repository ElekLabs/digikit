// The files of a card that the Provisioner would install after a boot, worked out on the host before there is a boot: the system package, the port file and
// the services the ticked modules need, the modules, and the selection that enables them. The plan of WHAT to install is the Provisioner's own
// (`ProvisionPlan`: a package step or none, the defaults or none) and the same rules the after-boot install applies (`resolveModules`, `longPathOf`,
// `requireBuilt`, `mergeSelection`); only the writer differs: the after-boot install puts these files over the runtime's protocol, the desktop host reads
// them from its own store (`cardRequest` names where) and the card build (`build_card`) encodes them into the module store.
import type { CardRequest, StoreSource } from '../host/workspace.ts';
import type { HeaderReader } from '../modules/header-reader.ts';
import { servicePath } from '../modules/card-store.ts';
import { isBuilt } from '../modules/library-module.ts';
import { longPathOf, refusedText, resolveModules } from '../modules/install-plan.ts';
import type { RuntimeIdentity } from '../modules/services.ts';
import type { InstallDeps, LibraryModule } from '../modules/transfer-types.ts';
import { SYSTEM_PACKAGE_PATH } from '../runtime/system-package.ts';
import type { SystemPackage } from '../runtime/activate-system-package.ts';
import { mergeSelection } from '../transfer/boot-selection.ts';
import { DefaultModuleError, installsDefaults, requireBuilt } from './default-modules-core.ts';
import type { ModuleInstaller } from './module-installer.ts';
import type { ProvisionPlan } from './provisioner.ts';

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
  /** The plan installs the defaults, so the card needs no install after its boot: the card is set up (the rule of the after-boot install, `installsDefaults`). */
  setUp: boolean;
}

/** What the plan needs of the host: the modules as built for the device and what resolves their services. `identity` is the runtime the card will boot. */
export interface CardInputs {
  library: LibraryModule[];
  /** The ids of `library` that did not build, with the reason (`DefaultOps.build`'s answer). */
  failures: Record<string, string>;
  deps: InstallDeps;
  reader: HeaderReader;
  identity: RuntimeIdentity;
  /** The store paths the card already selects (the +Drive folder's `selection.txt`): the plan's modules are added after them, as the after-boot install adds to what the runtime loaded. */
  selected: string[];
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
  if (!installsDefaults(ids)) return { files, selection: [], setUp: false };
  const { library, failures, deps, reader, identity, selected } = inputs;
  // a module that is not built has no bytes to put on the card
  const by = new Map(library.filter(isBuilt).map((m) => [m.id, m]));
  requireBuilt(ids, failures, (id) => (by.has(id) ? id : undefined));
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
  // every one has a store path: a module of unknown type was refused above
  const modules = ids.flatMap((id) => {
    const m = by.get(id)!;
    return m.group === null ? [] : [m];
  });
  for (const m of modules)
    files.push({ path: m.path, from: libraryFile(plan.device, m.entry ?? m.path), bytes: m.bytes });
  const added = modules.map((m) => m.path);
  return { files, selection: mergeSelection(selected, added), setUp: true };
}

const readPackage = async (read: () => Promise<SystemPackage>): Promise<Uint8Array> => (await read()).bytes;

export const cardRequest = (plan: CardPlan): CardRequest => ({
  files: plan.files.map(({ path, from }) => ({ path, from })),
  selection: plan.selection,
  setUp: plan.setUp,
});
