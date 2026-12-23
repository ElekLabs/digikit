// The `DIGI_DEVICE` rule, in one place: which devices exist and how the variable narrows a list of them. Pure (no vitest import), so the
// device test files (emulator/devices.ts) and the needs of a test (device-needs.ts, read by the Nx plugin) use the same code.
import type { Device } from './firmware-inputs.ts';

/** Every device a test file can name; `st` has a cold boot only. */
export const KNOWN_DEVICES: readonly Device[] = ['dt2', 'dn2', 'st'];

/** `list` narrowed to the device in `env.DIGI_DEVICE` when it is set; an unknown name is an error. */
export function narrowToDigiDevice(
  list: readonly Device[],
  env: Readonly<Record<string, string | undefined>>,
): Device[] {
  const only = env.DIGI_DEVICE;
  if (only === undefined || only === '') return [...list];
  if (!KNOWN_DEVICES.includes(only as Device))
    throw new Error(`DIGI_DEVICE must be one of ${KNOWN_DEVICES.join(', ')}, got '${only}'`);
  return list.filter((device) => device === only);
}
