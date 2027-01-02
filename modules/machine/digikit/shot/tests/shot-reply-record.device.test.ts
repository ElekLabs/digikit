import { expect } from 'vitest';
import { Session, usesRealDspFor } from '@digi/test-support/device';
import { daemonBinary } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { modulePath } from '@digi/workbench-core/modules/module-path.ts';
import { LEVEL, OURS, TRAILER, peek, readRecord, takeRecords, trailerBytesWritten } from '@digi/regression/runtime/reply-record.ts';
import path from 'node:path';
import { RATE, captureNote, onset, until } from './shot-support.ts';
import { REPLY_ACK, REPLY_ACK_WORDS, REPLY_MEMORY_ACK, REPLY_MEMORY_ACK_WORDS } from '../../../../../packages/sharc-rig-kit/src/gen_reply.ts';
import { replyByte } from '../../../../../packages/sharc-rig-kit/src/reply.ts';
import { expectPollEmulated } from '@digi/regression/runtime/waits.ts';
import { dn2Tests, planePages, type Dn2 } from './shot-dn2-support.ts';

// DN2 OS 1.12, the reply record against stock (docs/findings/257) with SHOT and the samples service: the firmware sends the record to the computer
// (the slot rows as audio, +0x16 and the trailer as meters), so an image of ours must leave every byte of it as stock does. While nothing plays,
// only the status halfword (+0x1a, +0x1b) is ours: with a sample loaded, after a load that failed, after one that was cancelled and after the
// modules are unloaded. While SHOT plays, the header but +0x16 and the rows are stock's at rest, and the trailer keeps stock's zeros. While a
// sample loads, two acknowledgements may stand in the lowest byte of some samples (at most -90 dBFS): the sample pool's, and core/dsp-link's
// while the load's track table is written. How long they stay (750 blocks after the last frame) is held on the rig
// (runtime/platform/dsp-memory-port/tests); here they are gone when the wait for stock's bytes ends.

usesRealDspFor('the bytes of the reply record are what the DSP and the sample receiver leave there');

/** The record bytes of the `words` reply words from `first`: the lowest byte of a 24-bit sample each. */
const lowBytes = (first: number, words: number) =>
  Array.from({ length: words }, (_, w) => [0, 1, 2, 3].map((i) => replyByte(first + w, i))).flat();
const MEMORY_ACK_BYTES = new Set(lowBytes(REPLY_MEMORY_ACK, REPLY_MEMORY_ACK_WORDS));
const LINK_BYTES = new Set(lowBytes(REPLY_ACK, REPLY_ACK_WORDS));
const BLOCKS = 24;

dn2Tests('DN2 reply record with SHOT: idle, playing, loading and unloaded', 'shot-reply-record', ['a', 'q'], async (c: Dn2) => {
  const { runtime, session, dk, api, settle, log, phase, file, artifacts, pool, fixtures } = c;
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
  // what stock holds there at rest, and while a note of its own sounds on the same track
  const stock = await Session.start({ device: 'dn2', firmware: '1.12', dsp: 'sharc', binary: daemonBinary('dn2') });
  let atRest: number[];
  let sounding: number[][];
  try {
    const record = await peek(stock, lit);
    atRest = (await taken(stock, record))[0]!;
    await stock.client.inputButton(stock.key('TRIG 1'), true);
    sounding = await taken(stock, record);
  } finally {
    await stock.close();
  }
  const record = await peek(session, lit);
  /** The bytes of each record that are not ours to write and differ from stock's at rest; `skip` names more that may differ. */
  const differing = (records: number[][], skip: (at: number) => boolean = () => false) =>
    records.map((r) => r.flatMap((byte, at) => (!OURS(at) && !skip(at) && byte !== atRest[at] ? [at] : [])));
  const clean = Array(BLOCKS).fill([]);
  /** Every byte but ours is stock's again: the wait ends when the acknowledgement has gone. */
  const stockAgain = async (where: string) => {
    await expectPollEmulated(session, async () => differing([await readRecord(session, record)])[0]!, (value) => expect(value).toEqual([]), {
      emulatedMs: 2000,
      intervalMs: 100,
    });
    expect(differing(await taken(session, record)), where).toEqual(clean);
  };
  await phase('loaded-and-idle', async () => {
    expect(await api.select(file('a'), 0), 'select a').toBe(0);
    expect((await settle(0)).state).toBe(3);
    await stockAgain('a sample loaded, nothing plays');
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
    expect(differing(records, (at) => at >= TRAILER || LEVEL.includes(at)), 'SHOT plays').toEqual(clean);
    expect(trailerBytesWritten(records, sounding), 'trailer bytes that stock holds at zero').toEqual([]);
  });

  await phase('failed-load', async () => {
    expect(await api.add(file('none')), 'add a file that is not on the card').toBe(1);
    expect((await settle(1)).state, 'the load failed').toBeLessThan(0);
    await stockAgain('after a load that failed');
    expect(await api.clear(1)).toBe(0);
  });

  await phase('cancelled-load', async () => {
    const before = (await pool()).pages;
    expect(await api.add(file('q')), 'add q').toBe(1);
    await expect.poll(async () => (await pool()).pages, { interval: 30, timeout: 60_000 }).toBeGreaterThan(before);
    expect(await api.clear(1), 'clear while it loads').toBe(0);
    await stockAgain('after a load that was cancelled');
    const q = fixtures.q!;
    expect((await pool()).pages - before, 'the load stopped before its last page').toBeLessThan(planePages(q.frames) * q.channels);
  });

  await phase('loading', async () => {
    expect(await api.add(file('q')), 'add q').toBe(1);
    await expect.poll(async () => (await api.status(1)).state, { interval: 30, timeout: 60_000 }).toBe(2);
    // records of the whole load: the job starts at the next UI pass and reads the card before its first page
    const records: number[][] = [];
    while ((await api.status(1)).state === 2) records.push(...(await taken(session, record)));
    const bytes = [...new Set(differing(records).flat())];
    log.loading = { bytes };
    expect(bytes.filter((at) => !MEMORY_ACK_BYTES.has(at) && !LINK_BYTES.has(at)), 'only the low bytes of the two acknowledgements').toEqual([]);
    expect(bytes.filter((at) => MEMORY_ACK_BYTES.has(at)).length, 'the acknowledgement of the pool was seen').toBeGreaterThan(0);
    expect((await settle(1)).state).toBe(3);
    await stockAgain('after the load');
  });

  // last: the modules that need the samples service go, and the code of the receiver with them
  await phase('unloaded', async () => {
    for (const store of [modulePath('digikit/shot', 'Machines'), modulePath('test/track-select', 'Tools')])
      expect((await dk.unloadAndWait(store)).result, `unload ${store}`).toBe(0);
    await stockAgain('unloaded');
  });
});
