// The files of a card that the Provisioner would install after a boot, worked out on the host before there is a boot: the system package, the port file and
// the services the ticked modules need, the modules, and the selection that enables them. The plan of WHAT to install is the Provisioner's own
// (`ProvisionPlan`: a package step or none, the defaults or none) and the same rules the after-boot install applies (`resolveServices`, `requireBuilt`,
// `selectionPaths`); only the writer differs: the after-boot install puts these files over the runtime's protocol, `cardSeed` lays them out as the files
// of the card's `digikit/` folder, where the card build (`build_card`) encodes them into the store.
import type { HeaderReader } from '../modules/header-reader.ts';
import { servicePath } from '../modules/card-store.ts';
import { readNeeds, resolveServices, tableProblem, type RuntimeIdentity } from '../modules/services.ts';
import type { InstallDeps, LibraryModule } from '../modules/transfer-types.ts';
import { SYSTEM_PACKAGE_PATH } from '../runtime/system-package.ts';
import type { SystemPackage } from '../runtime/activate-system-package.ts';
import { DefaultModuleError, requireBuilt, selectionPaths } from './default-modules-core.ts';
import type { ModuleInstaller } from './module-installer.ts';
import type { ProvisionPlan } from './provisioner.ts';

/** A file of the card's module store: its store path (`modules/<kind>/<author>-<name>.dkm`) and its bytes. */
export interface StoreFile {
  path: string;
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
}

/** The text of a module the service check refused: the one the after-boot install reports. */
export const refusedText = (service: string, kind: string): string =>
  `not installed: it needs the ${service} service and the workbench has no matching one (${kind})`;

/**
 * The card of `plan` for the runtime of `inputs.identity`, as a fresh card: nothing is on it, nothing is loaded. A failure names the module, as the after-boot
 * install does.
 */
export async function planCard(
  plan: Pick<ProvisionPlan, 'device' | 'systemPackage' | 'defaults'>,
  installer: Pick<ModuleInstaller, 'ticked'>,
  inputs: CardInputs,
): Promise<CardPlan> {
  const files: StoreFile[] = [];
  if (plan.systemPackage) files.push({ path: SYSTEM_PACKAGE_PATH, bytes: await readPackage(plan.systemPackage.read) });
  const ids = plan.defaults ? installer.ticked(plan.device) : [];
  if (ids.length === 0) return { files, selection: [] };
  const { library, failures, deps, reader, identity } = inputs;
  const by = new Map(library.map((m) => [m.id, m]));
  requireBuilt(ids, failures, (id) => by.get(id)?.path);
  const longId = ids.map((id) => by.get(id)!).find((m) => m.path_error);
  if (longId) throw new DefaultModuleError(longId.id, longId.path_error!);
  const resolved = resolveServices(
    ids.map((id) => {
      const { bytes } = by.get(id)!;
      return { id, needs: readNeeds(reader, bytes), tableProblem: tableProblem(reader, bytes) };
    }),
    deps.services,
    identity,
    deps.runtimeServices,
    deps.ports,
  );
  const refusal = resolved.refused[0];
  if (refusal) throw new DefaultModuleError(refusal.module, refusedText(refusal.service, refusal.kind));
  if (resolved.port) files.push({ path: resolved.port.path, bytes: resolved.port.bytes });
  for (const s of resolved.order) files.push({ path: servicePath(s.stem), bytes: s.bytes });
  for (const id of ids) files.push({ path: by.get(id)!.path, bytes: by.get(id)!.bytes });
  return { files, selection: selectionPaths([], ids, (id) => by.get(id)?.path, ids[0]!) };
}

const readPackage = async (read: () => Promise<SystemPackage>): Promise<Uint8Array> => (await read()).bytes;

/** A file of the card's +Drive folder: its path relative to the folder's root. */
export interface SeedFile {
  name: string;
  bytes: Uint8Array;
}

/** The selection file of the folder's `digikit/` (`plusdrive_format::SELECTION_FILE`): one store path a line, load order. */
export const SELECTION_SEED = 'digikit/selection.txt';

/** The plan as the files of the card's folder: the store is the folder `digikit/`, so a store path `p` is `digikit/p`. A plan with no selection writes no selection file. */
export function cardSeed(plan: CardPlan): SeedFile[] {
  const seed = plan.files.map((f) => ({ name: `digikit/${f.path}`, bytes: f.bytes }));
  if (plan.selection.length)
    seed.push({ name: SELECTION_SEED, bytes: new TextEncoder().encode(plan.selection.join('\n') + '\n') });
  return seed;
}
