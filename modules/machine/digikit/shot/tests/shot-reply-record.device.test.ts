import { expect } from 'vitest';
import { Session, usesRealDspFor } from '@digi/test-support/device';
import { daemonBinary } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { LEVEL, OURS, TRAILER, peek, readRecord, takeRecords } from '@digi/regression/runtime/reply-record.ts';
import path from 'node:path';
import { RATE, captureNote, onset, until } from './shot-support.ts';
import { REPLY_ACK, REPLY_ACK_WORDS, REPLY_POOL, REPLY_POOL_WORDS } from '../../../../../packages/sharc-rig-kit/src/gen_reply.ts';
import { replyByte } from '../../../../../packages/sharc-rig-kit/src/reply.ts';
import { expectPollEmulated } from '@digi/regression/runtime/waits.ts';
import { dn2Tests, type Dn2 } from './shot-dn2-support.ts';

// DN2 OS 1.12, the reply record against stock (docs/findings/257) with SHOT and the samples service: the firmware sends the slot rows to the
// computer as audio, so an image of ours must leave every byte of them as stock does. While a sample is loaded and while it plays, only the
// status halfword (+0x1a, +0x1b) is ours. While a sample loads and for the half second after, two acknowledgements may stand in the lowest byte
// of some samples (at most -90 dBFS): the sample pool's, and core/dsp-link's while the load's track table is written; then those bytes are
// stock's again.

usesRealDspFor('the bytes of the reply record are what the DSP and the sample receiver leave there');

/** The record bytes of the `words` reply words from `first`: the lowest byte of a 24-bit sample each. */
const lowBytes = (first: number, words: number) =>
  Array.from({ length: words }, (_, w) => [0, 1, 2, 3].map((i) => replyByte(first + w, i))).flat();
const POOL_BYTES = new Set(lowBytes(REPLY_POOL, REPLY_POOL_WORDS));
const LINK_BYTES = new Set(lowBytes(REPLY_ACK, REPLY_ACK_WORDS));
const BLOCKS = 24;

dn2Tests('DN2 reply record with SHOT: idle, playing and loading a sample', 'shot-reply-record', ['a', 'q'], async (c: Dn2) => {
  const { runtime, session, api, settle, log, phase, file, artifacts } = c;
  const lit = portAnchorAddress('dn2', '1.12', 'cf.link.site.reply_copy_lit');
  /** Records of `BLOCKS` consecutive blocks, the emulator stepped. */
  const taken = async (of: Session, record: number) => {
    await of.client.call('run.mode', { mode: 'paused' });
    try {
      return await takeRecords(of, record, BLOCKS);
    } finally {
      await of.client.call('run.mode', { mode: 'free' });
    }
  };
  // what stock holds there at rest
  const stock = await Session.start({ device: 'dn2', firmware: '1.12', dsp: 'sharc', binary: daemonBinary('dn2') });
  let atRest: number[];
  try {
    atRest = (await taken(stock, await peek(stock, lit)))[0]!;
  } finally {
    await stock.close();
  }
  const record = await peek(session, lit);
  /** The header and row bytes of each record that are neither ours to write nor what stock holds. */
  const stray = (records: number[][]) =>
    records.map((r) => r.flatMap((byte, at) => (at < TRAILER && !OURS(at) && !LEVEL.includes(at) && byte !== atRest[at] ? [at] : [])));
  const clean = Array(BLOCKS).fill([]);
  /** The records since the sender's last frame are stock's again: the acknowledgement stays up 750 blocks (0.5 s). */
  const ackGone = () =>
    expectPollEmulated(session, async () => stray([await readRecord(session, record)])[0]!, (value) => expect(value).toEqual([]), {
      emulatedMs: 2000,
      intervalMs: 100,
    });
  await phase('loaded-and-idle', async () => {
    expect(await api.select(file('a'), 0), 'select a').toBe(0);
    expect((await settle(0)).state).toBe(3);
    await ackGone();
    expect(stray(await taken(session, record)), 'a sample loaded, nothing plays').toEqual(clean);
  });

  await phase('playing', async () => {
    let records: number[][] = [];
    // the note is captured too: the proof that the records are of a playing sample
    const cap = await captureNote(runtime, path.join(artifacts, 'playing.wav'), async (clock) => {
      await until(clock, (await clock()) + 0.3 * RATE);
      records = await taken(session, record);
      await until(clock, (await clock()) + 0.2 * RATE);
    });
    expect(onset(cap), 'SHOT is audible').toBeGreaterThanOrEqual(0);
    expect(stray(records), 'SHOT plays').toEqual(clean);
  });

  await phase('loading', async () => {
    const got = await api.add(file('q'));
    expect(got, 'add q').toBe(1);
    await expect.poll(async () => (await api.status(1)).state, { interval: 30, timeout: 60_000 }).toBe(2);
    // records of the whole load: the job starts at the next UI pass and reads the card before its first page
    const records: number[][] = [];
    while ((await api.status(1)).state === 2) records.push(...(await taken(session, record)));
    const differs = stray(records);
    log.loading = { bytes: [...new Set(differs.flat())] };
    const bytes = [...new Set(differs.flat())];
    expect(bytes.filter((at) => !POOL_BYTES.has(at) && !LINK_BYTES.has(at)), 'only the low bytes of the two acknowledgements').toEqual([]);
    expect(bytes.filter((at) => POOL_BYTES.has(at)).length, 'the acknowledgement of the pool was seen').toBeGreaterThan(0);
    expect((await settle(1)).state).toBe(3);
    await ackGone();
    expect(stray(await taken(session, record)), 'half a second after the load').toEqual(clean);
  });
});
