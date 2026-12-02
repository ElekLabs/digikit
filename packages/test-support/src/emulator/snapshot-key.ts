import fs from 'node:fs';
import path from 'node:path';
import { repoRoot } from '../firmware-inputs.ts';

/**
 * The directory name of a daemon's boot-snapshot store: the guest key plus the snapshot format when both are known, else the daemon build key.
 *
 * A stored snapshot is the state of the guest code (CPU cores, peripherals, timing, the card bytes) saved by the host's snapshot code, so it
 * is valid for any daemon build with the same guest key (`dist/bytes/daemon-guest-<device>.key`, `emud_key.guest_key_of`: the daemon key without
 * the host plumbing) and the same snapshot container (`SNAPSHOT_FORMAT`, pinned in `packages/emulator/control/contract-pins.json`). A build
 * that changed only host plumbing therefore restores the snapshots of the build before it. When either is missing the store is keyed on the
 * daemon build, as before.
 */
export function snapshotKey(input: {
  daemonKey: string;
  guestKey?: string;
  format?: number;
  /** `full`: `guestKey` is the full daemon key (`DIGI_DAEMON_KEY=full`), so a plumbing change moves the store too. */
  kind?: KeyKind;
}): string {
  const { daemonKey, guestKey, format, kind = 'guest' } = input;
  if (!guestKey || format === undefined) return daemonKey;
  return `${kind}-${guestKey}-f${format}`;
}

export type KeyKind = 'guest' | 'full';

/** Which key device tests follow: the full daemon key under `DIGI_DAEMON_KEY=full` (the scheduled full tier), else the guest key. */
export const keyKindOf = (environ: NodeJS.ProcessEnv = process.env): KeyKind =>
  environ.DIGI_DAEMON_KEY === 'full' ? 'full' : 'guest';

const KEY_FILE = (kind: KeyKind, device: string): string => `dist/bytes/daemon-${kind}-${device}.key`;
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
 * The guest key (or with `kind` full, the full key) of the daemon BINARY of DEVICE, written by `verify_build daemons` for the binary listed in `dist/daemons.json`. A binary
 * that is not that one (a custom `DIGI_EMUD_<DEV>`, another build) has no known guest key: undefined.
 */
export function guestKeyOf(
  binary: string,
  device: string,
  kind: KeyKind = keyKindOf(),
  root = repoRoot(),
): string | undefined {
  const listed = readText(path.join(root, 'dist/daemons.json'));
  if (listed === undefined) return undefined;
  try {
    const entry = (JSON.parse(listed) as Record<string, string>)[`DIGI_EMUD_${device.toUpperCase()}`];
    if (!entry || path.resolve(entry) !== path.resolve(binary)) return undefined;
  } catch {
    return undefined;
  }
  const key = readText(path.join(root, KEY_FILE(kind, device)))?.trim();
  return key && /^[0-9a-f]{16,}$/.test(key) ? key : undefined;
}
