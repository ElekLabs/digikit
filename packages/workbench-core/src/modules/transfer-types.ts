// The shapes of the Transfer list and install: rows, view, events, install dependencies and the library module.
import type { Held } from './holders.ts';
import type { DkInfoFull, ModuleStateName, PoolEntry } from '@digi/dk-session';
import type { ManifestNeed } from '../library/manifest.ts';
import type { Group } from './module-path.ts';
import type { StoreUsage } from '../target-ops/store.ts';
import type { Needs } from './fit.ts';
import {
  type PortFile,
  type RuntimeIdentity,
  type ServiceFile,
  type ServiceRef,
  type ServiceRefusal,
} from './services.ts';
import { type Compatibility } from '../library/compatibility.ts';

/** One row of the list: a built module (`id` set) or a card file that matches none (`id` null). */
export interface TransferRow {
  id: string | null;
  /** Where the file is on the card; absent when it is not on the card. What delete, load, reload and LOADS names use. */
  card_path?: string;
  /** Where an install puts the library's build; absent on a card file row (`id` null). */
  target_path?: string;
  /** The header's id is not in the library (absent while the header is not read). */
  not_in_library?: boolean;
  /** The id of the module that this card file is a second copy of: another card file is that module. */
  second_copy?: string;
  /** The library entry the row came from, when its path differs from the card path (an imported file's own path): what Remove acts on. */
  entry?: string;
  name: string;
  label?: string;
  /** Null: the type is unknown (the header table cannot be read). */
  group: Group | null;
  test: boolean;
  version: string | null;
  /** The size of the library file; 0 for a source module with no build yet (shown as a dash). */
  file_size: number;
  /** The size of the file on the card, when it is there: the On device list shows it, not the library row's. */
  card_size?: number;
  arena?: number;
  dsp?: number;
  /** What a load of the module takes, inferred from its contents (docs/design/digikit-dkm.md, "Needs are inferred"); `file_size` is its size. */
  needs?: Needs;
  /** The platform modules the module's manifest requires (a source module only): ids the firmware image must carry, shown in the dependency popover. */
  platform_requires?: string[];
  on_card: 'yes' | 'no' | 'other version';
  /** Why this runtime does not load the card file because it was built for another one: the loader's header rule, or, while the header is unknown, its verdict at the last boot. */
  other_runtime?: string;
  /** The card file has a higher version than the library's: an install would downgrade it. */
  card_newer?: boolean;
  /** This runtime does not load the library's own built file (an old imported `.dkm`): an install cannot update the module. */
  library_old?: boolean;
  loaded: boolean;
  /** Why the module is not loaded although the last boot selected it (`moduleStateText`): the boot plan's refusal or the load's failure; set only for such a file, and for a loaded one the device holds until a restart. */
  not_loaded?: string;
  /** The module's state at the last boot (REFUSED, FAILED or SKIPPED) when `not_loaded` is set. */
  load_state?: ModuleStateName;
  /** The runtime word the card file was built for, when `not_loaded` is set and its header is read. */
  built_runtime?: number;
  fits?: boolean | null;
  warnings?: string[];
  known?: boolean;
  /** A card-only file that is not read (yet): its name, group and version are not known. */
  unread?: boolean;
  /** The card file is cut short, empty or has a bad sector. Its name, group and version are what its header still says. */
  damaged?: boolean;
  /** The library services a module needs, with their state on the card. */
  services?: ServiceRef[];
  /** Hard service needs of the copy on the card, including dependencies of its installed services. */
  card_services?: CardServiceRef[];
  /** For a `.dks` file on the card: the files on the card that hard-need it. */
  needed_by?: string[];
  /** For a `.dkport` on the card built for another firmware than the device runs: that firmware's identity (16 hex digits). Such a file stays on the card but serves no module now. */
  for_firmware?: string;
  /** Why the module cannot install with the services of this workbench and the runtime of the device. */
  service_refusal?: ServiceRefusal;
}

export type CardServiceRef =
  | { label: string; state: 'not on device'; path?: never; version?: never; size?: never }
  | { label: string; state: 'on device'; path: string; version: number; size: number }
  | { label: string; state: 'damaged'; path: string; version?: never; size?: never };

export interface TransferView {
  device: string;
  runtime: string;
  free_bytes: number;
  loaded: string[];
  /** What the loaded modules hold of the services' pools (`loadedClaims`), for the sentence of a full resource. */
  held?: readonly Held[];
  /** CAPACITY of the device (null: it has none): the figures the fit of each module is judged by. */
  capacity?: readonly PoolEntry[] | null;
  /** The resident core is running without the system package. */
  coreOnly?: boolean;
  modules: TransferRow[];
  card_only: TransferRow[];
  /** What Replace on the Transfer page writes (`cardReplaces`): module ids, and the paths of service and port files. */
  replaces?: { modules: string[]; services: string[] };
  /** The store by kind (modules, services, data, samples, other) with its free space: the storage bar of the page. Absent when the card could not be listed. */
  usage?: StoreUsage;
  /** Keep service files selectable when incomplete card reads prevent automatic service cleanup. */
  incomplete_card_needs?: boolean;
  /** The library of this device is not known (not read yet, or it failed): nothing is said of what it does or does not hold. */
  library_unknown?: boolean;
  /** Card headers are still to be read or decoded: nothing is said of unused services or the port file. */
  facts_pending?: boolean;
  /** Why the device's header reads ended early: shown on the device side with Try Again. */
  read_error?: string;
  /** The service refusals of the library modules (also on their rows); set only when the view was built with `InstallDeps`. */
  refusals?: ServiceRefusal[];
}

/** What a service-aware install, view and delete need (`install(..., deps)`): the workbench's `.dks` files and the port files of the firmware versions it knows. */
export interface InstallDeps {
  /** The `.dks` files of the workbench: they go on the card as built, with no firmware bytes in them. */
  services: ServiceFile[];
  /** The port files of the workbench (`ports/<device>-<version>.dkport`). The one whose FW item equals the device's `fw_id` goes on the card with the services; with none, a module that needs a service or the port file is refused (`no-port`). */
  ports: PortFile[];
  runtimeIdentity: (info: DkInfoFull) => RuntimeIdentity;
  /** The name hashes of the services the runtime itself provides (no `.dks` file). */
  runtimeServices: Set<number>;
  /** Infers the needs of a `.dks` (the same reader as `libraryModule`'s `needsOf`); without it a service row has no needs and adds nothing to the fit. */
  needsOf?: (file: Uint8Array) => Needs | null;
}

/**
 * The events of install and delete. `upload`, `skip`, `progress` and `verify` of a service carry `kind: 'service'` (absent: a module); a service-aware
 * install also emits `{ event: 'refuse', refusal }` (a module that fails the service check), a delete emits `{ event: 'delete', path, why?: 'unused-service' }`
 * and `{ event: 'keep', path, by }` (a `.dks` that a module on the card still needs), and `{ event: 'unchecked', paths }` (files whose needs are unknown, so nothing is deleted as unused). A service that runs now keeps its card file: `{ event: 'held', id, kind: 'service', path }`.
 */
export interface TransferEvent {
  event: string;
  /** Of a `refuse` event. */
  refusal?: ServiceRefusal;
  /** Of a `keep` event: the files on the card that need the service. */
  by?: string[];
  [k: string]: unknown;
}

export type Emit = (e: TransferEvent) => void;

/** The fields of a .dkm header (docs/design/digikit-dkm.md) the list shows. */
export interface HeaderInfo {
  name: string;
  version: string;
  group: Group | null;
  size: number;
}

/** A module of the library that can be installed: its type is known. */
export type InstallableModule = LibraryModuleFields & ModuleContent & InstallableFields;

interface InstallableFields {
  group: Group;
  /** The store path the file is uploaded to: `modules/<kind>/<author>-<name>.dkm` (`modulePath`). */
  path: string;
  /** Set when `modulePath` refused the id (too long): the module is listed with this text and not installed. */
  path_error?: string;
}

/** A built file whose header table cannot be read: listed (refused as built for an older runtime) and removable, never installed. It has no card path. */
export type UnreadableModule = LibraryModuleFields & ModuleContent & UnreadableFields;

interface UnreadableFields {
  group: null;
  path?: never;
  path_error?: never;
}

export type LibraryModule = InstallableModule | UnreadableModule;

/** A module with its file. */
export type BuiltModule = LibraryModule & { bytes: Uint8Array };

/** What a module of the library holds: the bytes of its built file, or the manifest facts of a source that is not built. Only a built one can be written. */
export type ModuleContent =
  | { bytes: Uint8Array; uncompiled?: never }
  | {
      bytes?: never;
      /** A source module (package or repository folder) that is not compiled yet: its header fields come from its manifest, `hash` is '', `file_size` is the cached build's size or 0. The install compiles it (`TransferLibrary.read`). */
      uncompiled: { needs: ManifestNeed[]; requires: string[] };
    };

/** A module of the library folder: its header fields, its needs (none when the loader would refuse the file) and its hash. */
interface LibraryModuleFields extends Omit<HeaderInfo, 'group'> {
  needs: Needs | null;
  /** The module id (the header's name: `<author/name>`). */
  id: string;
  label: string;
  test: boolean;
  /** The library file this module was read from (its scan path), when that is not `path`. */
  entry?: string;
  /** `fileHashHex` of the file: what the store's LIST and VERIFY say of it. */
  hash: string;
  file_size: number;
  /** Whether the target accepts the module (library/compatibility.ts); set when the view is built against a target. */
  compatibility?: Compatibility;
}
