// The state of the Default modules list for the life of the app (`createDefaultModules`): which entries the user unticked (kept in the app's storage), and the
// ModuleInstaller over them. The rules are in default-modules-core.ts; the app gives the entries and the install through `FirmwareEnv.defaultModules`.
import { createSignal } from 'solid-js';
import {
  parseUnticked,
  patchSetFor,
  tickedIds,
  withTick,
  type DefaultModuleEntry,
  type Unticked,
} from './default-modules-core.ts';
import { remembered, type KeyValue } from '../storage.ts';
import type { FirmwareEnv } from './env.ts';
import { createModuleInstaller } from './module-installer.ts';

const KEY = 'digikit.defaultModules.unticked';
const BOOT_KEY = 'digikit.customBootScreen';

export function createDefaultModules(env: FirmwareEnv, storage: KeyValue) {
  const readUnticked = (): Unticked => {
    try {
      return parseUnticked(storage.get(KEY));
    } catch {
      return {};
    }
  };

  const [unticked, setUnticked] = createSignal<Unticked>(readUnticked());

  /** The Custom boot screen toggle (core/introblank in the patch roots), off by default; kept in the storage. */
  const [bootValue, setBootValue] = remembered<'0' | '1'>(storage, BOOT_KEY, (v) => (v === '1' ? '1' : '0'));
  const customBootScreen = (): boolean => bootValue() === '1';
  const setCustomBootScreen = (on: boolean): void => setBootValue(on ? '1' : '0');

  /** The patch set the page prepares: `device`, or `device-introblank` with the toggle on. */
  const patchSet = (): string => patchSetFor(customBootScreen());

  function setTick(device: string, id: string, on: boolean): void {
    const next = withTick(unticked(), device, id, on);
    setUnticked(next);
    storage.set(KEY, JSON.stringify(next));
  }

  /** The list for a device, or none where the app has no default modules (the site). */
  const entriesFor = (device: string): DefaultModuleEntry[] => env.defaultModules?.entries(device) ?? [];

  /** The ids ticked for the device, in list order. */
  const tickedFor = (device: string): string[] => tickedIds(entriesFor(device), unticked(), device);

  /** The install of the ticked defaults after a boot or a flash (the Provisioner calls it); its `postRun` is what the Firmware page shows. */
  const installer = createModuleInstaller({
    ticked: tickedFor,
    install: env.defaultModules?.install,
    log: env.log,
  });

  return {
    unticked,
    customBootScreen,
    setCustomBootScreen,
    patchSet,
    setTick,
    entriesFor,
    tickedFor,
    installer,
  };
}
export type DefaultModulesApp = ReturnType<typeof createDefaultModules>;
