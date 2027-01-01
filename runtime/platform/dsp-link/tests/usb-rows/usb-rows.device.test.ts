/**
 * The contract against stock for the bytes that go to USB (docs/findings/257). The ColdFire sends every byte of the reply record's slot rows to the USB
 * host as audio, so an image of ours with nothing loaded must give the rows stock gives, byte for byte, but for the low bytes of [dsp.reply]. Anybody
 * who writes elsewhere fails this, whoever it is: core/dsp-link, a hook of another module, a service. DSP mode sharc: the DSP writes these bytes.
 *
 * Idle, stock sends digital silence, so the comparison is exact. With a note the two images cannot be compared sample for sample (the effects'
 * modulation runs free, and the note lands on another block), so the returns are held to their own level: a write into some rows of a block raises
 * them above the other rows of the same signal.
 */
import path from 'node:path';
import { encoder, MS, repoRoot } from '@digi/test-support';
import { Session } from '@digi/test-support/device';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { daemonBinary, describeOn } from '@digi/regression/runtime/devices.ts';
import { expect, test } from 'vitest';
import { REPLY_DIAG_WORDS, REPLY_LINK_WORDS } from '../../../../../packages/sharc-rig-kit/src/gen_reply.ts';
import { replyByte } from '../../../../../packages/sharc-rig-kit/src/reply.ts';

const [ROWS_AT, ROW, ROWS] = [0x1c, 0x54, 32];
const ENCODERS = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'].map((k) => `ENC ${k}`);
const [IDLE_BLOCKS, PLAY_BLOCKS] = [24, 48];
/** The row channels of the reverb and chorus returns. */
const RETURNS = [22, 23, 24, 25];
/** The rows that the fault table lay in before (finding 257), against all the others. */
const LOW_ROWS = (r: number): boolean => r >= 1 && r <= 16;

const ours = new Set<number>();
for (let w = 0; w < REPLY_LINK_WORDS + REPLY_DIAG_WORDS; w++) for (let i = 0; i < 4; i++) ours.add(replyByte(w, i));

/** The slot rows of the ColdFire's copy of the last reply record. */
async function readRows(session: Session, record: number): Promise<number[]> {
  const first = record + ROWS_AT;
  const words = await Promise.all(
    Array.from({ length: (ROW * ROWS) / 4 }, (_, k) => session.client.call<{ value: number }>('mem.cf.peek', { addr: first + 4 * k })),
  );
  return words.flatMap(({ value }) => [24, 16, 8, 0].map((s) => (value >>> s) & 0xff));
}

/** Row byte `k` is one of ours. */
const isOurs = (k: number): boolean => ours.has(ROWS_AT + k);
const withoutOurs = (rows: number[]): number[] => rows.map((b, k) => (isOurs(k) ? 0 : b));

/** The 24-bit sample of row `r`, channel `c`. */
const sample = (rows: number[], r: number, c: number): number => {
  const at = ROW * r + 3 * c;
  return (((rows[at]! << 24) | (rows[at + 1]! << 16) | (rows[at + 2]! << 8)) >> 8) + 0;
};

/** The level in dB of a return channel over some rows of some blocks, without our bytes (a quiet return would show nothing else). */
function level(blocks: number[][], channel: number, rows: (r: number) => boolean): number {
  const values = blocks.flatMap((b) => Array.from({ length: ROWS }, (_, r) => r).filter(rows).map((r) => sample(withoutOurs(b), r, channel)));
  return 10 * Math.log10(values.reduce((sum, v) => sum + v * v, 0) / values.length + 1);
}

async function runBlocks(session: Session, blocks: number): Promise<void> {
  const now = (await session.client.call<{ dsp_frames: number }>('status')).dsp_frames;
  await session.client.runUntil({ frames: now + blocks });
}

/** The rows of the next `blocks` blocks. */
async function take(session: Session, record: number, blocks: number): Promise<number[][]> {
  const out: number[][] = [];
  for (let k = 0; k < blocks; k++) {
    await runBlocks(session, 1);
    out.push(await readRows(session, record));
  }
  return out;
}

/** Every parameter of the FX page full up and a note held, until the returns sound; then some blocks of it. */
async function play(session: Session, record: number): Promise<number[][]> {
  // Panel input as a stepped session drives it: the guest takes it while the emulator steps. A turn of many detents at once is lost.
  const wait = (ms: number) => session.client.step(ms * MS);
  await session.client.inputTap(session.key('FX'), 50 * MS);
  await wait(300);
  for (const enc of ENCODERS) {
    for (let turn = 0; turn < 6; turn++) {
      await session.client.inputTurn(encoder(enc), 24);
      await wait(40);
    }
  }
  await session.client.inputButton(session.key('TRIG 1'), true);
  await expect
    .poll(
      async () => {
        await runBlocks(session, 16);
        const rows = await readRows(session, record);
        return RETURNS.some((c) => level([rows], c, () => true) > 0);
      },
      { timeout: 120_000, interval: 1 },
    )
    .toBe(true);
  await runBlocks(session, 600);
  return take(session, record, PLAY_BLOCKS);
}

function contract(device: 'dt2' | 'dn2', firmware: string) {
    test('with nothing loaded they are the rows of stock but for the low bytes of [dsp.reply], and a note leaves the returns whole', async () => {
      const lit = portAnchorAddress(device, firmware, 'cf.link.site.reply_copy_lit');
      const run = async <T>(patched: boolean, body: (session: Session, record: number) => Promise<T>) => {
        const runtime = patched ? { runtime: { patchSet: 'device' } } : {};
        // a Digitakt II track plays a sample: its card is the device runs' folder of test samples
        const card = device === 'dt2' ? { card: path.join(repoRoot(), 'out/runs/patchkit/samples') } : {};
        const session = await Session.start({ device, firmware, dsp: 'sharc', binary: daemonBinary(device), ...card, ...runtime });
        try {
          const record = (await session.client.call<{ value: number }>('mem.cf.peek', { addr: lit })).value;
          await session.client.call('run.mode', { mode: 'paused' });
          return await body(session, record);
        } finally {
          await session.close();
        }
      };
      const stock = await run(false, (session, record) => take(session, record, IDLE_BLOCKS));
      const [idle, playing] = await run(true, async (session, record) => [
        await take(session, record, IDLE_BLOCKS),
        await play(session, record),
      ]);
      expect(idle!.map(withoutOurs)).toEqual(stock.map(withoutOurs));
      // a silent return (all zero) passes the level check for nothing: at least one must carry the note
      expect(RETURNS.filter((c) => level(playing!, c, () => true) > 40).length, 'returns that sound').toBeGreaterThan(1);
      for (const channel of RETURNS) {
        const rest = level(playing!, channel, (r) => !LOW_ROWS(r));
        expect(Math.abs(level(playing!, channel, LOW_ROWS) - rest), `channel ${channel}`).toBeLessThan(3);
      }
    });
}

describeOn('dt2', 'the slot rows that go to USB on the Digitakt II', () => contract('dt2', '1.17'));
describeOn('dn2', 'the slot rows that go to USB on the Digitone II', () => contract('dn2', '1.12'));
