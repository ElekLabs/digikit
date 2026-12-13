import { cardRig } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { cardStore, deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import type { Device } from '@digi/test-support';
import { RING_SYMBOLS } from '@digi/regression/runtime/runtime-menu.ts';

/** Shared by settings.device.test.ts and storage/card-images.device.test.ts. */

export const ROUTE = 'fx/route/test/dyn-fx-gain';
export const SEND = 'fx/send/test/dyn-fx-gain';
export const AMOUNTS = Buffer.from([0, 127, 64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 100]);
export const DELAY_MS = 2000; // the runtime writes the record this long after the last change
export const SECTOR = 512;
export const MODULE = 'test/c-demo';
export const byte = (n: number) => Buffer.from([n]);
export const text = (s: string) => Buffer.from(s);

export const suiteName = (device: Device) => `${device.toUpperCase()} ${FIRMWARE[device]} settings store`;

/** The card rig of a settings describe block, with the store layout of the device. */
export function settingsCase(device: Device) {
  const s = cardStore(device);
  const first = s.first;
  const headerB = deviceProfile(device).card.store.header_b_sector;
  const limit = headerB - first;
  const sectors = s.end - first;
  const settingsArea = [s.setA, s.setB];
  const kit = cardRig(device, 'settings', {
    dsp: 'zero',
    roots: RT,
    symbols: ['DKRT_MAILBOX', 'DKRT_CARD', ...RING_SYMBOLS],
    // an empty selection record: the area is ours, the settings copies are zero
    initial: () => ({ selection: [] }),
    // the settings copies (the empty header pair is claimed only by a data write into a blank range with no record, which no boot does now)
    storeExtra: [...settingsArea, first, first + limit],
  });
  // The boot counts itself in the selection record (a boot writes copy B, the stable-period clear writes A), so the selection sectors are no
  // evidence about the settings store: these tests look at every other store sector.
  const written = async () => (await kit.storeWrites()).filter((x) => x !== s.selA && x !== s.selB);
  return { s, first, headerB, limit, sectors, settingsArea, kit, written };
}
