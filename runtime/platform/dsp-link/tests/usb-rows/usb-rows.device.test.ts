/**
 * The contract against stock for the bytes that go to USB (docs/findings/257). The ColdFire sends every byte of the reply record's slot rows to the USB
 * host as audio, so an image of ours with nothing loaded must give the rows stock gives, byte for byte, but for the low bytes of [dsp.reply]. Anybody
 * who writes elsewhere fails this, whoever it is: core/dsp-link, a hook of another module, a service. DSP mode sharc: the DSP writes these bytes.
 */
import { encoder } from '@digi/test-support';
import { Session } from '@digi/test-support/device';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { expect, test } from 'vitest';
import { REPLY_DIAG_WORDS, REPLY_LINK_WORDS } from '../../../../../packages/sharc-rig-kit/src/gen_reply.ts';
import { replyByte } from '../../../../../packages/sharc-rig-kit/src/reply.ts';

const [ROWS_AT, ROW, ROWS] = [0x1c, 0x54, 32];
const ENCODERS = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'];
/** Blocks compared with no note, and from the first block that a note's effects reach the returns. */
const [IDLE_BLOCKS, PLAY_BLOCKS] = [24, 48];
/** Channels 22 to 25 of a row: the reverb and chorus returns. */
const [RETURNS_FROM, RETURNS_TO] = [3 * 22, 3 * 26];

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
const returnsSound = (rows: number[]): boolean => rows.some((b, k) => b !== 0 && !isOurs(k) && k % ROW >= RETURNS_FROM && k % ROW < RETURNS_TO);

async function runBlock(session: Session): Promise<void> {
  const now = (await session.client.call<{ dsp_frames: number }>('status')).dsp_frames;
  await session.client.runUntil({ frames: now + 1 });
}

/** The rows of some idle blocks, then of some blocks of a note with every FX parameter of the track full up. */
async function capture(session: Session, at: number): Promise<{ idle: number[][]; playing: number[][] }> {
  await session.client.call('run.mode', { mode: 'paused' });
  const take = async (blocks: number) => {
    const out: number[][] = [];
    for (let k = 0; k < blocks; k++) {
      await runBlock(session);
      out.push(await readRows(session, at));
    }
    return out;
  };
  const idle = await take(IDLE_BLOCKS);
  const advance = async (blocks: number) => {
    const now = (await session.client.call<{ dsp_frames: number }>('status')).dsp_frames;
    await session.client.runUntil({ frames: now + blocks });
  };
  await session.client.inputTap(session.key('FX'), 1_000_000);
  await advance(150);
  for (const enc of ENCODERS) {
    await session.client.inputTurn(encoder(enc), 127);
    await advance(20);
  }
  await advance(300);
  await session.client.inputButton(session.key('TRIG 1'), true);
  let k = 0;
  for (; k < 600; k++) {
    await runBlock(session);
    if (returnsSound(await readRows(session, at))) break;
  }
  expect(k, 'the note reaches the effect returns').toBeLessThan(600);
  return { idle, playing: await take(PLAY_BLOCKS) };
}

for (const device of ['dt2', 'dn2'] as const) {
  const firmware = device === 'dt2' ? '1.17' : '1.12';
  describeOn(device, `the slot rows that go to USB on ${device.toUpperCase()}`, () => {
    test('with nothing loaded they are the rows of stock but for the low bytes of [dsp.reply], idle and playing', async () => {
      const lit = portAnchorAddress(device, firmware, 'cf.link.site.reply_copy_lit');
      const run = async (patched: boolean) => {
        const session = await Session.start({ device, firmware, dsp: 'sharc', ...(patched ? { runtime: { patchSet: 'device' } } : {}) });
        try {
          const at = (await session.client.call<{ value: number }>('mem.cf.peek', { addr: lit })).value;
          return await capture(session, at);
        } finally {
          await session.close();
        }
      };
      const stock = await run(false);
      const patched = await run(true);
      expect(patched.idle.map(withoutOurs)).toEqual(stock.idle.map(withoutOurs));
      expect(patched.playing.map(withoutOurs)).toEqual(stock.playing.map(withoutOurs));
    });
  });
}
