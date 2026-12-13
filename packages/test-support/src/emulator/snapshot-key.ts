import fs from 'node:fs';
import path from 'node:path';
import { repoRoot } from '../firmware-inputs.ts';

/**
 * The directory name of a daemon's boot-snapshot store: the guest key plus the snapshot format when both are known, else the daemon build key.
 *
 * A stored snapshot is the state of the guest code (CPU cores, peripherals, timing, the card bytes) saved by the host's snapshot code, so it
 * is valid for any daemon build with the same guest key (`dist/bytes/daemon-guest-<device>.key`, `guestKeyOf` of tools/nx/emud-key.mjs: the daemon key without
 * the host plumbing) and the same snapshot container (`SNAPSHOT_FORMAT`, pinned in `packages/emulator/control/contract-pins.json`). A build
 * that changed only host plumbing therefore restores the snapshots of the build before it. When either is missing the store is keyed on the
 * daemon build, as before.
 */
export function snapshotKey(input: { daemonKey: string; guestKey?: string; format?: number }): string {
  const { daemonKey, guestKey, format } = input;
  if (!guestKey || format === undefined) return daemonKey;
  return `guest-${guestKey}-f${format}`;
}

const KEY_FILE = (device: string): string => `dist/bytes/daemon-guest-${device}.key`;
const CONTRACT_PINS = 'packages/emulator/control/contract-pins.json';

function readText(file: string): string | undefined {
  try {
    return fs.readFileSync(file, 'utf8');
  } catch {
    return undefined;
  }
}

/** The snapshot format version of the checkout's controller (`snapshot.version` of the contract pins), when the pins file exists. */
export function snapshotFormat(root = repoRoot()): number | undefined {
  const text = readText(path.join(root, CONTRACT_PINS));
  if (text === undefined) return undefined;
  try {
    const version = (JSON.parse(text) as { snapshot?: { version?: unknown } }).snapshot?.version;
    return typeof version === 'number' && Number.isInteger(version) ? version : undefined;
  } catch {
    return undefined;
  }
}

/**
 * The guest key of the daemon BINARY of DEVICE, written by `verify_build daemons` for the binary listed in `dist/daemons.json`. A binary
 * that is not that one (a custom `DIGI_EMUD_<DEV>`, another build) has no known guest key: undefined.
 */
export function guestKeyOf(binary: string, device: string, root = repoRoot()): string | undefined {
  const listed = readText(path.join(root, 'dist/daemons.json'));
  if (listed === undefined) return undefined;
  try {
    const entry = (JSON.parse(listed) as Record<string, string>)[`DIGI_EMUD_${device.toUpperCase()}`];
    if (!entry || path.resolve(entry) !== path.resolve(binary)) return undefined;
  } catch {
    return undefined;
  }
  const key = readText(path.join(root, KEY_FILE(device)))?.trim();
  return key && /^[0-9a-f]{16,}$/.test(key) ? key : undefined;
}
