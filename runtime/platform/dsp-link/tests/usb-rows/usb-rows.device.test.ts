/**
 * The contract against stock for the bytes that go to USB (docs/findings/257). The ColdFire sends every byte of the reply record's slot rows to the USB
 * host as audio, so an image of ours that nobody reads and that transfers nothing must give the rows stock gives, byte for byte, with no exception.
 * Anybody who writes a row fails this: core/dsp-link, a hook of another module, a service. DSP mode sharc: the DSP writes these bytes.
 *
 * Idle, stock sends digital silence, so the comparison is exact. With a note the two images cannot be compared sample for sample (the effects'
 * modulation runs free, and the note lands on another block), so each channel is held to its own level: a write into some rows of a block raises
 * them above the other rows of the same signal.
 */
import path from 'node:path';
import { encoder, MS, repoRoot } from '@digi/test-support';
import { Session } from '@digi/test-support/device';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { daemonBinary, describeOn } from '@digi/regression/runtime/devices.ts';
import { expect, test } from 'vitest';
import {
  REPLY_HDR_BEAT,
  REPLY_HDR_STATE,
  REPLY_HEADER_BYTES,
  REPLY_ROW_BYTES,
  REPLY_ROWS,
  REPLY_SAMPLE_BYTES,
  REPLY_STATE_MAGIC,
} from '../../../../../packages/sharc-rig-kit/src/gen_reply.ts';

const CHANNELS = REPLY_ROW_BYTES / REPLY_SAMPLE_BYTES;
const ENCODERS = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'].map((k) => `ENC ${k}`);
const [IDLE_BLOCKS, PLAY_BLOCKS] = [24, 48];
/** The rows that the fault table once lay in (finding 257), against all the others. */
const LOW_ROWS = (r: number): boolean => r >= 1 && r <= 16;

const peek = async (session: Session, addr: number): Promise<number> => (await session.client.call<{ value: number }>('mem.cf.peek', { addr })).value >>> 0;

/** A header word of the ColdFire's copy of the last reply record: the low half first. */
const headerWord = async (session: Session, record: number, word: number): Promise<number> => {
  const value = await peek(session, record + 4 * word);
  return ((value >>> 16) | (value << 16)) >>> 0;
};

/** The slot rows of the ColdFire's copy of the last reply record. */
async function readRows(session: Session, record: number): Promise<number[]> {
  const first = record + REPLY_HEADER_BYTES;
  const words = await Promise.all(Array.from({ length: (REPLY_ROW_BYTES * REPLY_ROWS) / 4 }, (_, k) => peek(session, first + 4 * k)));
  return words.flatMap((value) => [24, 16, 8, 0].map((s) => (value >>> s) & 0xff));
}

/** The 24-bit sample of row `r`, channel `c`. */
const sample = (rows: number[], r: number, c: number): number => {
  const at = REPLY_ROW_BYTES * r + REPLY_SAMPLE_BYTES * c;
  return ((rows[at]! << 24) | (rows[at + 1]! << 16) | (rows[at + 2]! << 8)) >> 8;
};

/** The level in dB of a channel over some rows of some blocks. */
function level(blocks: number[][], channel: number, rows: (r: number) => boolean): number {
  const picked = Array.from({ length: REPLY_ROWS }, (_, r) => r).filter(rows);
  const values = blocks.flatMap((b) => picked.map((r) => sample(b, r, channel)));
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
        return rows.some((b) => b !== 0);
      },
      { timeout: 120_000, interval: 1 },
    )
    .toBe(true);
  await runBlocks(session, 600);
  return take(session, record, PLAY_BLOCKS);
}

function contract(device: 'dt2' | 'dn2', firmware: string) {
  test('nobody reads and nothing is transferred: the rows are stock\'s, and a note leaves them whole', async () => {
    const lit = portAnchorAddress(device, firmware, 'cf.link.site.reply_copy_lit');
    const run = async <T>(patched: boolean, body: (session: Session, record: number) => Promise<T>) => {
      const runtime = patched ? { runtime: { patchSet: 'device' } } : {};
      // a Digitakt II track plays a sample: its card is the device runs' folder of test samples
      const card = device === 'dt2' ? { card: path.join(repoRoot(), 'out/runs/patchkit/samples') } : {};
      const session = await Session.start({ device, firmware, dsp: 'sharc', binary: daemonBinary(device), ...card, ...runtime });
      try {
        const record = await peek(session, lit);
        await session.client.call('run.mode', { mode: 'paused' });
        return await body(session, record);
      } finally {
        await session.close();
      }
    };
    const stock = await run(false, (session, record) => take(session, record, IDLE_BLOCKS));
    const ours = await run(true, async (session, record) => {
      // our DSP code is there and runs: its header words, which are never sent
      expect((await headerWord(session, record, REPLY_HDR_STATE)) & 0xffff, 'the link writes this record').toBe(REPLY_STATE_MAGIC);
      const beat = await headerWord(session, record, REPLY_HDR_BEAT);
      const idle = await take(session, record, IDLE_BLOCKS);
      expect((await headerWord(session, record, REPLY_HDR_BEAT)) - beat, 'and it counts the blocks').toBeGreaterThanOrEqual(IDLE_BLOCKS);
      return { idle, playing: await play(session, record) };
    });
    expect([stock.length, ours.idle.length, ours.playing.length]).toEqual([IDLE_BLOCKS, IDLE_BLOCKS, PLAY_BLOCKS]);
    expect(ours.idle).toEqual(stock);
    const channels = Array.from({ length: CHANNELS }, (_, c) => c);
    const sounding = channels.filter((c) => level(ours.playing, c, () => true) > 40);
    expect(sounding.length, 'channels that sound').toBeGreaterThan(1);
    for (const channel of sounding) {
      const rest = level(ours.playing, channel, (r) => !LOW_ROWS(r));
      expect(Math.abs(level(ours.playing, channel, LOW_ROWS) - rest), `channel ${channel}`).toBeLessThan(3);
    }
  });
}

describeOn('dt2', 'the slot rows that go to USB on the Digitakt II', () => contract('dt2', '1.17'));
describeOn('dn2', 'the slot rows that go to USB on the Digitone II', () => contract('dn2', '1.12'));
