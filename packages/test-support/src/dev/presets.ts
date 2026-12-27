import { closureOf, type ModuleManifest } from '../emulator/module-manifests.ts';
import { digikitRowIndex } from '../digikit-rows.ts';
import type { Device } from '../firmware-inputs.ts';
import { BASE_PATCH_SET, type DevRequest } from './request.ts';

/** A named view of the device: what to load, the keys that open it and the frame to take. */
export interface Preset {
  request: Pick<DevRequest, 'target' | 'store' | 'trace'>;
  keys: string;
  /** The device the keys are written for; undefined: any device of the module kinds. */
  only?: Device;
}

/** The keys that open SETTINGS, go down to a row (`DOWN*N` presses, or `menu:last`, the last row read from the menu state), open it and take a frame. */
const settingsKeys = (to: string, shot: string) => `tap:NO,tap:SETTINGS,wait:400,${to},tap:YES,wait:600,shot:${shot}`;

/** The real DIGIKIT menu of the system package. */
export const MENU_PRESET: Preset = {
  request: { target: BASE_PATCH_SET, store: [], trace: false },
  keys: settingsKeys('tap:DOWN*8', 'digikit-menu'),
  only: 'dn2',
};

/** The module kinds the faceplate preview can show. */
const RUNTIME_KINDS = ['machine', 'fx', 'service'];

/** Tool kinds: a module that opens a page of its own, from a menu row. */
const TOOL_KINDS = ['tool', 'raw'];

/**
 * A tool's keys, from the stock SETTINGS list, whose last row is DIGIKIT (a `raw` fixture that adds rows of its own with `dk_ui_settings_row` adds them behind it, so the last one is
 * its row). A module with a DIGIKIT row (`dk_module_menu_row`) goes on to that row, found by its text; one without stays on the view the last row opens.
 */
const toolKeys = (row: string | undefined, moduleRows: readonly string[]) =>
  settingsKeys(
    row === undefined ? 'menu:last' : `menu:last,tap:YES,wait:600,tap:DOWN*${digikitRowIndex(row, moduleRows)}`,
    'module',
  );

/** Stock machine rows to step through from the first one to the preview's row, per device (the stock rows differ). */
const MACHINE_ROWS: Record<string, number> = { dt2: 7, dn2: 5 };

/**
 * A module id from a full id or an unambiguous leaf alias (`pluck`). With `allowMissing`, a full id is taken as it is (to stop its daemon after its manifest is gone).
 */
export function resolveModuleId(
  name: string,
  manifests: ReadonlyMap<string, ModuleManifest>,
  allowMissing = false,
): string {
  if (allowMissing && /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(name)) return name;
  if (manifests.has(name)) return name;
  const matches = [...manifests.keys()].filter((id) => id.split('/').pop() === name);
  if (matches.length === 1) return matches[0]!;
  if (matches.length > 1) throw new Error(`ambiguous module ${JSON.stringify(name)}: ${matches.toSorted().join(', ')}`);
  throw new Error(`unknown module ${JSON.stringify(name)}`);
}

/**
 * The preview of one module: it goes on the card of the `emulator` image and is selected at boot. A machine is opened on its source row (the first machine
 * follows the stock rows of the device), a tool by `toolKeys`, anything else in DIGIKIT, MODULES. Its dependencies must be in the base set.
 */
export function modulePreset(
  name: string,
  device: Device,
  patchSets: Readonly<Record<string, readonly string[]>>,
  manifests: ReadonlyMap<string, ModuleManifest>,
): { id: string; preset: Preset } {
  const id = resolveModuleId(name, manifests);
  const read = (m: string) => {
    const found = manifests.get(m);
    if (!found) throw new Error(`unknown module ${JSON.stringify(m)}`);
    return found;
  };
  const kind = read(id).type;
  if (!kind || ![...RUNTIME_KINDS, ...TOOL_KINDS].includes(kind))
    throw new Error(`${id}: dk:module needs a machine, fx, service or tool (got ${JSON.stringify(kind)})`);
  const available = new Set(closureOf(patchSets[BASE_PATCH_SET] ?? [], read));
  const missing = closureOf([id], read).filter((m) => m !== id && !available.has(m));
  if (missing.length)
    throw new Error(
      `${id}: dependencies absent from ${device} ${BASE_PATCH_SET} patch set: ${missing.toSorted().join(', ')}`,
    );
  const wait = { wait_ms: 80 };
  const keys =
    kind === 'machine'
      ? JSON.stringify([
          ...Array(4).fill({ tap: 'NO' }),
          { tap: ['TRK', 'TRIG 1'] },
          { tap: ['FUNC', 'SRC'] },
          ...Array.from({ length: 16 }, () => [{ tap: 'UP' }, wait]).flat(),
          ...Array.from({ length: MACHINE_ROWS[device] ?? 5 }, () => [{ tap: 'DOWN' }, wait]).flat(),
          { tap: 'YES' },
          { wait_ms: 300 },
          { tap: 'YES' },
          { wait_ms: 300 },
          { shot: 'module' },
        ])
      : TOOL_KINDS.includes(kind)
        ? toolKeys(
            read(id).menuRow,
            closureOf([id], read).flatMap((m) => read(m).menuRow ?? []),
          )
        : 'tap:NO,tap:SETTINGS,wait:400,tap:DOWN*8,tap:YES,wait:600,tap:UP*8,tap:DOWN*3,tap:YES,wait:600,shot:module';
  return { id, preset: { request: { target: BASE_PATCH_SET, store: [`${id}*`], trace: false }, keys } };
}
