// `wb screen OUT.png [--every S --count N] [--scale N]`: the firmware's own screenshot (stock MidiRpc type 0x04: the 1024 bytes of the OLED shadow
// buffer, 128x64 at 1 bit per pixel) through the workbench's dk-session code (`DkSession.screen`), written as a grayscale PNG scaled up (default 4).
// Read-only; no runtime needed. With --count the files are NAME-000.png, NAME-001.png, ... and --every S waits S seconds between shots.
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { oledPng } from '../../packages/test-support/src/oled-png.ts';

export const screenUsage =
  'wb screen OUT.png [--every S --count N] [--scale N]   (the firmware screenshot, MidiRpc 0x04; with --port SUB or --emu [--run-dir DIR])';

/** The file of shot I of COUNT: OUT itself for one shot, else NAME-000.ext, NAME-001.ext, ... */
export function shotPath(out, i, count) {
  if (count === 1) return out;
  const ext = path.extname(out);
  return path.join(path.dirname(out), `${path.basename(out, ext)}-${String(i).padStart(3, '0')}${ext}`);
}

/** Take the shots with SESSION and write them; returns the files. `pause(ms)` waits between shots; `log(file)` reports each file as it is written. */
export async function screenCommand({ session, out, every, count, scale, pause, log, fail }) {
  if (!out) fail(`usage: wb ${screenUsage}`);
  const n = count === undefined ? 1 : Number(count);
  const wait = every === undefined ? 0 : Number(every);
  const px = scale === undefined ? 4 : Number(scale);
  if (!Number.isInteger(n) || n < 1) fail('--count is a whole number of 1 or more');
  if (!Number.isInteger(px) || px < 1) fail('--scale is a whole number of 1 or more');
  if (!(wait >= 0)) fail('--every is a number of seconds');
  if (every !== undefined && n < 2) fail('--every needs --count 2 or more');
  const files = [];
  for (let i = 0; i < n; i++) {
    const file = shotPath(out, i, n);
    mkdirSync(path.dirname(path.resolve(file)), { recursive: true });
    writeFileSync(file, oledPng(await session.screen(), px));
    files.push(file);
    log(file);
    if (i + 1 < n) await pause(wait * 1000);
  }
  return files;
}
