// What the library lists of a module without building it: the summary patchkit makes of a manifest (`module_summary.rs`). A repository module comes
// from the desktop's `lib_manifests`, an imported package from `pk_dkmod_read` (`DkmodInfo.manifest`); both are the same Rust parse.
import { parse } from 'smol-toml';
import { MODULE_TYPES } from '@digi/dk-session/gen_module_words';
import type { Group } from '../modules/module-path.ts';

const TYPE_GROUPS: Record<(typeof MODULE_TYPES)[number]['name'], Group> = {
  machine: 'Machines',
  fx: 'Effects',
  'lfo-shape': 'LFO shapes',
  tool: 'Tools',
  raw: 'Tools',
};
const GROUP_OF_TYPE = new Map<string, Group>(Object.entries(TYPE_GROUPS));

/** The Transfer group of a module by its manifest type; undefined for a type `sdk/decl` does not declare. */
export const groupOfType = (type: string): Group | undefined => GROUP_OF_TYPE.get(type);

/** The declared module types, comma separated, for an error text. */
export const moduleTypeNames = (): string => MODULE_TYPES.map((t) => t.name).join(', ');

/** A service the manifest asks for and the least version it accepts (`major.minor.patch`). */
export interface ManifestNeed {
  service: string;
  min_version: string;
}

export interface ModuleManifest {
  id: string;
  version: string;
  /** `[module] type`: machine, fx, raw, service or framework. */
  type: string;
  /** `[module] ports` (`<device>-<firmware>`): the devices the module is for; empty means any device. */
  ports: string[];
  needs: ManifestNeed[];
  /** `[module] requires`: the platform modules (ids such as `core/usb-bulk`) the firmware image must carry. */
  requires: string[];
  /** Loaded at run time from the card (a `.dkm` or `.dks`), not patched in. */
  runtime: boolean;
}

/** The device ids of a manifest's ports (`dn2-1.12` is device `dn2`); empty when it lists none (any device). */
export function manifestDevices(m: Pick<ModuleManifest, 'ports'>): string[] {
  return [...new Set(m.ports.map((p) => p.split('-')[0]!))];
}

/**
 * Whether the module of this id in a set of module.toml texts runs on the device: the one rule for which default modules a device gets (the desktop's edition
 * and `wb flash` both call it, each with the texts it reads). A module with no ports runs on any device; a module the texts lack is left to the install to refuse.
 */
export function supportsIn(texts: readonly string[], id: string, device: string): boolean {
  for (const text of texts) {
    const m = (parse(text) as { module?: { id?: string; ports?: string[] } }).module;
    if (m?.id !== id) continue;
    const devices = manifestDevices({ ports: m.ports ?? [] });
    return devices.length === 0 || devices.includes(device);
  }
  return true;
}
