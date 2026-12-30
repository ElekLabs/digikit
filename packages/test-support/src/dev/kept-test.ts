import fs from 'node:fs';
import path from 'node:path';
import { daemonBinary, snapshotStore } from '../emulator/devices.ts';
import type { RunDirClaim } from '../emulator/run-claim.ts';
import type { Device } from '../firmware-inputs.ts';
import type { DspMode } from '../session-policy.ts';
import { coreLibrary, daemonIdentity, devRunsRoot } from './request.ts';

/**
 * `dk:dev --test FILE` sets this for the vitest run it starts: a reusable rig then attaches to the kept daemon of its device and mode (and starts that
 * daemon the first time) instead of starting its own, and lets go of it at the end. A debugging path only: the write watch of the rig is off, and a gate
 * always starts a fresh daemon.
 */
export const KEPT_TEST_ENV = 'DIGI_KEPT_TEST';

export const keptTestOn = (env: NodeJS.ProcessEnv = process.env): boolean => env[KEPT_TEST_ENV] === '1';

/** Why a rig that needs a daemon of its own refuses under `--test` (one text for every such rig). */
export const keptTestRefusal = (what: string): string =>
  `dk:dev --test keeps one daemon for the cases of a file: ${what} needs a fresh daemon by its nature. Run it through nx (pnpm nx:pilot run <project>:test-device--<file>--<device>).`;

/** Under `--test`, a rig operation that restarts or resets the guest (a protocol restart, a wait for a reset: a fresh boot of the kept daemon) refuses; no-op otherwise. */
export function refuseFreshBoot(what: string, env: NodeJS.ProcessEnv = process.env): void {
  if (keptTestOn(env)) throw new Error(keptTestRefusal(`${what} (it boots the guest again)`));
}

/** The run directory name of the kept test daemon of a device in a DSP mode; the key of the daemon binary and core library is part of it, so another build never reuses it. */
export const keptTestDirName = (device: string, dsp: string, key: string): string =>
  `run-test-${device}-${dsp}${key ? `-b${key}` : ''}`;

/** Every kept test daemon directory of DEVICE below ROOT, whatever its mode and binary key. */
export function keptTestDirs(device: string, root: string = devRunsRoot()): string[] {
  if (!fs.existsSync(root)) return [];
  return fs
    .readdirSync(root, { withFileTypes: true })
    .filter((e) => e.isDirectory() && e.name.startsWith(`run-test-${device}-`) && !e.name.endsWith('-lock'))
    .map((e) => path.join(root, e.name))
    .toSorted();
}

/** The directory that serializes the `--test` runs of one device (two runs at once would share one daemon). */
export const keptTestLockDir = (device: string, root: string = devRunsRoot()): string =>
  path.join(root, `run-test-${device}-lock`);

/** The run directory and snapshot store of the kept test daemon (a claim that gives nothing back: the daemon outlives the file). */
export function keptTestClaim(device: Device, dsp: DspMode): RunDirClaim {
  const binary = daemonBinary(device);
  const dir = path.join(devRunsRoot(), keptTestDirName(device, dsp, daemonIdentity(binary, coreLibrary(device))));
  fs.mkdirSync(dir, { recursive: true });
  return { dir, snapshotDir: snapshotStore(binary, device) ?? path.join(dir, 'snapshots'), release() {} };
}
