/**
 * The contract against stock for the WHOLE reply record (docs/findings/257). The firmware reads or sends to the computer every byte of it but the
 * two at REPLY_BEAT_BYTE and REPLY_WHO_BYTE, so an image of ours must leave every other byte as stock does: the header (the stock sampler's words, its preview
 * position among them), the slot rows (audio on USB) and the trailer (meters, sent to USB). DSP mode sharc: the DSP writes these bytes.
 *
 * What can be compared byte for byte is compared so: idle, everything but the status halfword and word 0, which is the DSP's own measure of the
 * time its block took and so differs with any code added. With sound the two images cannot be compared sample for sample (the effects' modulation
 * runs free, and a note lands on another block): there the header is held to stock's values and each channel of the rows to one level over all rows
 * of a block, which a write into some rows would break. The track of our machine reaches the computer on another way than the rows, so with it
 * loaded the header and the rows are stock's at rest, byte for byte. The recorder's trim screen is held to stock's by what it shows: the preview's cursor.
 */
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { trackSetup, type RuntimeEvents } from '@digi/dk-session';
import { encoder, MS, repoRoot } from '@digi/test-support';
import { Session, usesRealDspFor } from '@digi/test-support/device';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { deviceProfile, portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { daemonBinary, describeOn } from '@digi/regression/runtime/devices.ts';
import { buildCard } from '@digi/regression/runtime/card-store.ts';
import { grid } from '@digi/regression/runtime/glyph-screen.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { cardPortFile, neededServices, servicePath } from '@digi/regression/runtime/service-files.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { afterAll, expect, test } from 'vitest';
import {
  REPLY_HEADER_BYTES,
  REPLY_ROW_BYTES,
  REPLY_ROWS,
  REPLY_SAMPLE_BYTES,
  REPLY_BEAT_BYTE,
  REPLY_WHO_BYTE,
} from '../../../../../packages/sharc-rig-kit/src/gen_reply.ts';

usesRealDspFor('the bytes of the reply record are what the DSP and every hook of ours leave there');

const RECORD_BYTES = REPLY_HEADER_BYTES + REPLY_ROWS * REPLY_ROW_BYTES + 32;
const CHANNELS = REPLY_ROW_BYTES / REPLY_SAMPLE_BYTES;
const ENCODERS = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'].map((k) => `ENC ${k}`);
const [IDLE_BLOCKS, PLAY_BLOCKS] = [16, 48];
/** The rows that the fault table once lay in (finding 257), against all the others. */
const LOW_ROWS = (r: number): boolean => r >= 1 && r <= 16;
/** Bytes that stock and ours may differ in: word 0 (the DSP's block time) and the status halfword. */
/** Where the trailer starts: the meters of the tracks, which stock moves whenever a track sounds. */
const TRAILER = REPLY_HEADER_BYTES + REPLY_ROWS * REPLY_ROW_BYTES;
const OURS = (at: number): boolean => at < 4 || at === REPLY_BEAT_BYTE || at === REPLY_WHO_BYTE;

const peek = async (session: Session, addr: number): Promise<number> => (await session.client.call<{ value: number }>('mem.cf.peek', { addr })).value >>> 0;

/** The ColdFire's copy of the last reply record. */
async function readRecord(session: Session, record: number): Promise<number[]> {
  const words = await Promise.all(Array.from({ length: RECORD_BYTES / 4 }, (_, k) => peek(session, record + 4 * k)));
  return words.flatMap((value) => [24, 16, 8, 0].map((s) => (value >>> s) & 0xff));
}

/** +0x16 is a level that the stock DSP measures (it is sent to USB): with sound it differs between two runs as the audio does, so the sounding cases leave it out. */
const LEVEL = [22, 23];
/** The bytes of the header that ours must share with stock's while something sounds. */
const header = (r: number[]) => r.slice(0, REPLY_HEADER_BYTES).filter((_, at) => !OURS(at) && !LEVEL.includes(at));
/** The bytes of a record that ours must share with stock's when nothing sounds. */
const shared = (r: number[]) => r.filter((_, at) => !OURS(at));

/** The 24-bit sample of row `r`, channel `c`. */
const sample = (record: number[], r: number, c: number): number => {
  const at = REPLY_HEADER_BYTES + REPLY_ROW_BYTES * r + REPLY_SAMPLE_BYTES * c;
  return ((record[at]! << 24) | (record[at + 1]! << 16) | (record[at + 2]! << 8)) >> 8;
};

/** The level in dB of a channel over some rows of some records. */
function level(records: number[][], channel: number, rows: (r: number) => boolean): number {
  const picked = Array.from({ length: REPLY_ROWS }, (_, r) => r).filter(rows);
  const values = records.flatMap((b) => picked.map((r) => sample(b, r, channel)));
  return 10 * Math.log10(values.reduce((sum, v) => sum + v * v, 0) / values.length + 1);
}

/** Every channel that sounds keeps one level over the rows: no write of ours is in some rows of it. */
function expectWholeRows(taken: number[][]) {
  const sounding = Array.from({ length: CHANNELS }, (_, c) => c).filter((c) => level(taken, c, () => true) > 40);
  expect(sounding.length, 'channels that sound').toBeGreaterThan(1);
  for (const c of sounding) expect(Math.abs(level(taken, c, LOW_ROWS) - level(taken, c, (r) => !LOW_ROWS(r))), `channel ${c}`).toBeLessThan(3);
}

/** A stepped session driven by the panel: the guest takes input while the emulator steps. */
const wait = (session: Session, ms: number) => session.client.step(ms * MS);
async function tap(session: Session, key: string, ms = 500) {
  await session.client.inputTap(session.key(key), 50 * MS);
  await wait(session, ms);
}
async function hold(session: Session, key: string, down: boolean, ms = 50) {
  await session.client.inputButton(session.key(key), down);
  await wait(session, ms);
}

async function takeRecords(session: Session, record: number, blocks: number): Promise<number[][]> {
  const out: number[][] = [];
  for (let k = 0; k < blocks; k++) {
    const now = (await session.client.call<{ dsp_frames: number }>('status')).dsp_frames;
    await session.client.runUntil({ frames: now + 1 });
    out.push(await readRecord(session, record));
  }
  return out;
}

/** Every parameter of the FX page full up and a note held; then some records of it. */
async function play(session: Session, record: number): Promise<number[][]> {
  await tap(session, 'FX', 300);
  for (const enc of ENCODERS)
    for (let turn = 0; turn < 6; turn++) {
      await session.client.inputTurn(encoder(enc), 24);
      await wait(session, 40);
    }
  await session.client.inputButton(session.key('TRIG 1'), true);
  await wait(session, 500);
  const out = await takeRecords(session, record, PLAY_BLOCKS);
  await hold(session, 'TRIG 1', false);
  await tap(session, 'NO', 300);
  return out;
}

/** The columns of a screen that differ from `quiet`, in the plot of the trim screen: the preview's cursor and nothing else. */
const cursor = (screen: boolean[][], quiet: boolean[][]): number[] =>
  Array.from({ length: screen[0]!.length }, (_, x) => x).filter((x) => screen.slice(12, 52).filter((row, y) => row[x] !== quiet[12 + y]![x]).length > 20);

/**
 * Records with the recorder, plays the recording in the trim screen and reads where the cursor is at three moments: one column per moment, which is
 * what shows the DSP's play position. The same keys give the same columns, within the few columns that the emulator's key timing moves them; a position that is not
 * the DSP's stays put or jumps by tens of columns.
 */
async function previewCursor(session: Session): Promise<number[]> {
  await tap(session, 'SAMPLING', 600);
  await tap(session, 'YES', 100);
  await wait(session, 1200);
  await tap(session, 'YES', 2000);
  const quiet = await grid(session);
  await hold(session, 'FUNC', true, 20);
  await hold(session, 'YES', true, 10);
  const out: number[] = [];
  for (let i = 0; i < 3; i++) {
    await wait(session, i === 0 ? 150 : 250);
    const columns = cursor(await grid(session), quiet);
    out.push(columns.at(-1) ?? 0);
  }
  await hold(session, 'YES', false);
  await hold(session, 'FUNC', false, 300);
  // discard the recording and leave the recorder
  await hold(session, 'FUNC', true, 100);
  await tap(session, 'NO', 800);
  await hold(session, 'FUNC', false, 300);
  await tap(session, 'NO', 800);
  return out;
}

/** Columns the cursor may differ by: one column is about 10 ms of the recording, and the cursor moves about 24 columns between two moments. */
const CURSOR_SLACK = 5;

function expectCursorAsStock(ours: number[], stock: number[]) {
  expect(stock[2]! - stock[0]!, 'stock\'s cursor moves').toBeGreaterThan(10);
  ours.forEach((column, i) => expect(Math.abs(column - stock[i]!), `cursor at moment ${i}: ${ours.join()} against stock's ${stock.join()}`).toBeLessThanOrEqual(CURSOR_SLACK));
}

interface Seen {
  idle: number[][];
  playing: number[][];
  cursor: number[] | undefined;
}

function contract(device: 'dt2' | 'dn2', firmware: string) {
  const lit = portAnchorAddress(device, firmware, 'cf.link.site.reply_copy_lit');
  // the Digitakt II has the recorder, and its tracks play samples: its card is the device runs' folder of test samples
  const sampler = deviceProfile(device).storage?.samples === 'stock-rpc';
  const card = sampler ? { card: path.join(repoRoot(), 'out/runs/patchkit/samples') } : {};
  let stockRun: Promise<Seen> | undefined;
  /** What stock shows, read once and used by both cases. */
  const stockSeen = () => (stockRun ??= plain(false));

  const plain = async (patched: boolean): Promise<Seen> => {
    const runtime = patched ? { runtime: { patchSet: 'device' } } : {};
    const session = await Session.start({ device, firmware, dsp: 'sharc', binary: daemonBinary(device), ...card, ...runtime });
    try {
      const record = await peek(session, lit);
      await session.client.call('run.mode', { mode: 'paused' });
      const idle = await takeRecords(session, record, IDLE_BLOCKS);
      const playing = await play(session, record);
      return { idle, playing, cursor: sampler ? await previewCursor(session) : undefined };
    } finally {
      await session.close();
    }
  };

  // a run-time machine on a track and a run-time effect in the chain, from a test fixture: their DSP code is called in every block
  const ID = 'test/commit-demo';
  const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
  let dir: string | undefined;
  afterAll(() => {
    if (dir) fs.rmSync(dir, { recursive: true, force: true });
  });
  const handle = runtimeRig(device, 'reply record with a machine and an effect', {
    lifecycle: 'fresh',
    image: { kind: 'daemon' },
    fresh: true,
    dsp: 'sharc',
    safety: { policy: 'off' },
    cards: {
      async cardImage() {
        dir = fs.mkdtempSync(path.join(os.tmpdir(), 'reply-record-'));
        // the rig reads the log through the debug module
        const services = neededServices([moduleArtifact(device, ID), moduleArtifact(device, 'digikit/debug')]).map(({ service, moduleId }) => ({ name: servicePath(service), file: moduleArtifact(device, moduleId) }));
        const chosen = [pack(ID), pack('digikit/debug')];
        return buildCard(device, { dir, modules: [cardPortFile(device), ...services, ...chosen], selection: chosen.map((m) => m.name) });
      },
    },
  }).fresh();

  test('with a machine and an effect of ours loaded and called: the header and the rows are stock\'s', async () => {
    const rt = handle.runtime;
    const { dk, session } = rt;
    await expectRuntimeBoot(rt);
    const events: RuntimeEvents = await rt.listen({ fromBoot: true });
    const assigned = await events.until('MACHINE_TYPE_ASSIGNED', (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(ID, 'cmach'), { withinMs: 1000 });
    const setup = trackSetup(dk, events, { ready: { clock: rt.clock, withinMs: 30_000 }, runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() } });
    await setup.setMachine(0, assigned.args[1]!);
    const record = await peek(session, lit);
    await session.client.call('run.mode', { mode: 'paused' });
    const stock = await stockSeen();
    await tap(session, 'TRIG 1', 300);
    await session.client.inputButton(session.key('TRIG 1'), true);
    await wait(session, 300);
    const playing = await takeRecords(session, record, PLAY_BLOCKS);
    await hold(session, 'TRIG 1', false);
    // the fixture's voice is silent and track 1 sends nothing to the effects: every byte of the header and the rows but ours is what stock has at rest
    const atRest = stock.idle[0]!;
    const differs = (r: number[]) => r.flatMap((byte, at) => (at < TRAILER && !OURS(at) && !LEVEL.includes(at) && byte !== atRest[at] ? [at] : []));
    expect(playing.map(differs), 'record bytes that differ from stock\'s at rest').toEqual(Array(PLAY_BLOCKS).fill([]));
    expect(playing.map((r) => r[REPLY_WHO_BYTE]), 'every module has returned at the end of a block').toEqual(Array(PLAY_BLOCKS).fill(0));
  });

  // after the case above: the rig's emulator runs free while another case runs, and its boot events would be gone from the log
  test('nothing of ours asked for: the whole record is stock\'s but for the status halfword', async () => {
    const stock = await stockSeen();
    const ours = await plain(true);
    expect([ours.idle.length, ours.playing.length]).toEqual([IDLE_BLOCKS, PLAY_BLOCKS]);
    // our DSP code is there and counts the blocks; nothing of ours runs
    const status = ours.idle.map((r) => r[REPLY_BEAT_BYTE]!);
    expect(new Set(status.map((s) => s & 0xf)).size, 'the block count changes').toBeGreaterThan(8);
    expect(ours.idle.map((r) => r[REPLY_WHO_BYTE]), 'nobody runs').toEqual(Array(IDLE_BLOCKS).fill(0));
    expect(ours.idle.map(shared)).toEqual(stock.idle.map(shared));
    expect(ours.playing.map(header)).toEqual(stock.playing.map(header));
    expectWholeRows(ours.playing);
    if (sampler) expectCursorAsStock(ours.cursor!, stock.cursor!);
  });
}

describeOn('dt2', 'the reply record on the Digitakt II', () => contract('dt2', '1.17'));
describeOn('dn2', 'the reply record on the Digitone II', () => contract('dn2', '1.12'));
