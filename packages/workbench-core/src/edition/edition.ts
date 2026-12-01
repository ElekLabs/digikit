// The edition of the app: which module lists it offers. This is policy, not a device fact (devices/*.toml hold facts): the developer edition
// installs the debug and remote modules by default; the user edition installs none and recommends none yet (usb-fast joins once it is proven on hardware).
// Each list is cut to the modules that support the device; the app says what supports what through `supports` (the module manifests' ports).
export type EditionKind = 'developer' | 'user';

/** Whether the module `id` runs on the device `device` (a module with no ports runs on any). */
export type SupportsDevice = (id: string, device: string) => boolean;

export interface Edition {
  readonly kind: EditionKind;
  /** The developer edition lists the repository's modules besides the imported ones. */
  readonly listsRepoModules: boolean;
  /** The module ids installed and enabled together with the firmware (ticked in the list; the user can untick). */
  defaultModules(device: string): string[];
  /** The module ids the app suggests for the device without installing them. */
  recommendedModules(device: string): string[];
}

const DEVELOPER_DEFAULTS = ['digikit/debug', 'digikit/remote'];

const LISTS: Record<EditionKind, { defaults: readonly string[]; recommended: readonly string[] }> = {
  developer: { defaults: DEVELOPER_DEFAULTS, recommended: [] },
  user: { defaults: [], recommended: [] },
};

/** The edition of `kind`; `kind` is read at each call (the app learns it from the host after it starts). */
export function createEdition(kind: () => EditionKind, supports: SupportsDevice): Edition {
  const list = (pick: 'defaults' | 'recommended') => (device: string) =>
    LISTS[kind()][pick].filter((id) => supports(id, device));
  return {
    get kind() {
      return kind();
    },
    get listsRepoModules() {
      return kind() === 'developer';
    },
    defaultModules: list('defaults'),
    recommendedModules: list('recommended'),
  };
}
