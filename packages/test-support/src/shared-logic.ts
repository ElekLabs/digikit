// device-literals: allow
import type { Device } from './firmware-inputs.ts';

/**
 * Test coverage policy: the devices that skip the shared-logic cases of a test that runs on several devices. These devices boot cold (no ready snapshot, no
 * cached half), so their half runs only the cases that need their firmware; the module logic the other devices cover is not repeated on them.
 */
const SKIP_SHARED_LOGIC: readonly Device[] = ['st'];

/** True when the device runs only the cases that need its firmware. */
export const skipsSharedLogic = (device: Device): boolean => SKIP_SHARED_LOGIC.includes(device);
