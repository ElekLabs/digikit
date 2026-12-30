// The USB concern file of a port (read through the port owner, @digi/devices/ports-vite) as text, loaded on demand: the emulator bulk link reads its USB
// port table addresses of the connected firmware from it (the app has no checkout at run time).
import { usbPortAddresses, type UsbPortAddresses } from '@digi/dk-session';
import { portConcern, portIds } from '@digi/devices/ports-vite';
import { parse } from 'smol-toml';

/** The USB port table addresses of the firmware `device` `version` runs, or undefined when there is no port of it. */
export async function portAddressesOf(device: string, version: string): Promise<UsbPortAddresses | undefined> {
  const id = `${device}-${version}`;
  if (!portIds().includes(id)) return undefined;
  const port = parse(await portConcern(id, 'usb')) as { anchor?: { name: string; addr?: number; src?: number }[] };
  return usbPortAddresses(port.anchor ?? []);
}
