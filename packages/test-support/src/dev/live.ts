import fs from 'node:fs';
import path from 'node:path';
import { readSocket } from '@digi/control-client/daemon';
import { daemonBinary, FIRMWARE, rigPlan, snapshotStore } from '../emulator/devices.ts';
import type { Device } from '../firmware-inputs.ts';
import { Session } from '../device/session.ts';
import { emulatorDk } from '../rig/waits.ts';
import { daemonPid } from './emu.ts';

export const LIVE_USAGE = 'usage: node tools/devtools/emu_live.mjs [--device dn2|dt2] --run-dir DIR';

/** One 16-bit mono 48 kHz WAV of N samples (the little-endian RIFF header and the data). */
export function wavBytes(samples: Int16Array): Buffer {
  const data = Buffer.alloc(samples.length * 2);
  samples.forEach((s, i) => data.writeInt16LE(s, i * 2));
  const head = Buffer.alloc(44);
  head.write('RIFF', 0);
  head.writeUInt32LE(36 + data.length, 4);
  head.write('WAVEfmt ', 8);
  head.writeUInt32LE(16, 16);
  head.writeUInt16LE(1, 20); // PCM
  head.writeUInt16LE(1, 22); // mono
  head.writeUInt32LE(48000, 24);
  head.writeUInt32LE(96000, 28);
  head.writeUInt16LE(2, 32);
  head.writeUInt16LE(16, 34);
  head.write('data', 36);
  head.writeUInt32LE(data.length, 40);
  return Buffer.concat([head, data]);
}

/** The three one-second samples of the DT2 live card (two sines and noise), written into DIR. */
export function makeLiveSamples(dir: string): void {
  fs.mkdirSync(dir, { recursive: true });
  const n = 48000;
  const sine = (hz: number) =>
    Int16Array.from({ length: n }, (_, i) => Math.trunc(0.5 * 32767 * Math.sin((2 * Math.PI * hz * i) / n)));
  let seed = 7;
  const noise = Int16Array.from({ length: n }, () => {
    seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
    return Math.trunc((seed / 0x100000000 - 0.5) * 32767);
  });
  fs.writeFileSync(path.join(dir, '1-sine220.wav'), wavBytes(sine(220)));
  fs.writeFileSync(path.join(dir, '2-sine880.wav'), wavBytes(sine(880)));
  fs.writeFileSync(path.join(dir, '3-noise.wav'), wavBytes(noise));
}

export interface LiveInfo {
  pid: number | undefined;
  socket: string | null;
  device: string;
}

/**
 * A free-running daemon on the stock image with the runtime patched in, for live checks of the desktop pages. The session owns the daemon
 * (`exitWithParent`): it ends when this process does, however that happens. `close` ends it now.
 */
export async function startLive(device: Device, runDir: string): Promise<{ session: Session; info: LiveInfo }> {
  const binary = daemonBinary(device);
  const snapshotDir = snapshotStore(binary, device);
  if (snapshotDir) fs.mkdirSync(snapshotDir, { recursive: true });
  let card: string | undefined;
  if (device === 'dt2') {
    // the DT2 boots on a card built from a folder; the DN2 on none
    card = path.join(runDir, 'samples');
    makeLiveSamples(card);
  }
  const session = await Session.start({
    device,
    firmware: FIRMWARE[device as keyof typeof FIRMWARE],
    // sharc on purpose: its users read the audio rate (memory_live), guest instructions and real-time factor (upload_bench) and the DSP load of the pages (ui_shots)
    dsp: rigPlan(device, { dsp: 'sharc' }).dsp,
    binary,
    runDir: path.join(runDir, 'run'),
    snapshotDir,
    mirror: true,
    runtime: {},
    card,
  });
  // the runtime answers its info request once its modules are loaded
  await emulatorDk(session).info();
  return { session, info: { pid: daemonPid(session.runDir), socket: readSocket(session.runDir), device } };
}

/** The command line of tools/devtools/emu_live.mjs: start, print `{"pid", "socket", "device"}`, wait for SIGINT or SIGTERM, stop the daemon. */
export async function liveMain(argv: string[], out: (line: string) => void = console.log): Promise<number> {
  const value = (name: string): string | undefined => {
    const i = argv.indexOf(name);
    return i < 0 ? undefined : argv[i + 1];
  };
  const device = value('--device') ?? 'dn2';
  const runDir = value('--run-dir');
  if (!runDir || !(device in FIRMWARE)) {
    console.error(LIVE_USAGE);
    return 2;
  }
  fs.mkdirSync(runDir, { recursive: true });
  const stop = new Promise<void>((resolve) => {
    for (const sig of ['SIGINT', 'SIGTERM'] as const) process.once(sig, () => resolve());
  });
  const { session, info } = await startLive(device as Device, path.resolve(runDir));
  out(JSON.stringify(info));
  await stop;
  await session.close();
  return 0;
}
