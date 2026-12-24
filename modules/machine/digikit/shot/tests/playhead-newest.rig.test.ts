// The playhead of a track that has two voices sounding on the Digitone II (sdk/dsp/contract/dk_playhead.inc): the voice with the later note stamp is published, whichever voice the block
// calls last, and the older voice is published again once the newer one has ended. The rig calls two voice slots of one track (owner 0) in the same block, as the engine's voice loop does,
// and clears the published word after the block, as the block tail of core/dsp-link does.
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { MachineRig, machineSpec, nw, publish, writePlanes } from '@digi/sharc-rig-kit';

const MODULE = 'digikit/shot';
// Not track 0 and not entry 0: a shift or mask that drifted would hide in zeros. The word is built by hand from the vector the Rust test asserts (`pack(5, 123_456) == 0x8a01_e240`, runtime/core/abi/src/playhead/tests.rs).
const TRACK = 5;
/** The pool entry both notes play (the SMP word is the entry << 8). */
const ENTRY = 5;
const FRAMES = 200;
const SAMPLE = readFileSync(path.join(import.meta.dirname, 'rig/ref/pcm-1-2.i16'));
const I16 = new DataView(SAMPLE.buffer, SAMPLE.byteOffset, SAMPLE.byteLength);
const PLANES = Array.from({ length: SAMPLE.byteLength / 2 }, (_, i) => I16.getInt16(2 * i, true));

/** Word 2 of a voice's state: the cursor (the frame the next block starts at). */
const CURSOR = 2;
/** The word of entry 5 with `frame`: bit 31 active, entry 5 in bits 25 to 28 (0x8a000000 is the vector's top half); bits 29 and 30 are the block tail's. */
const word = (frame: number) => (0x8a000000 | frame) >>> 0;

async function open(): Promise<MachineRig> {
  const spec = machineSpec(MODULE, 'dn2')!;
  const rig = await MachineRig.open(spec, { recordStores: true, track: 0, poison: true });
  writePlanes((a, w) => rig.poke(a, w), PLANES.slice(0, FRAMES), PLANES.slice(FRAMES, 2 * FRAMES));
  publish((a, w) => rig.poke(a, w), nw(rig.built.data[spec.sampleRecords!]!), ENTRY, FRAMES, 48000, 2);
  rig.poke(nw(rig.built.data._dk_playhead_sel!), TRACK + 1);
  // slot 0 is the older note and plays the whole sample; slot 1, the newer, plays the first 74 frames and ends first. Both belong to the track.
  const play = { sample: ENTRY << 8, start: 0, play: 768, pitch: 16384 };
  rig.use(0);
  rig.setOwner(TRACK);
  rig.setParams(Object.entries({ ...play, end: 32512 }));
  rig.select(1);
  rig.setOwner(TRACK);
  rig.setParams(Object.entries({ ...play, end: 12000 }));
  return rig;
}

/** One block: the voices in `order` are called, a note starts on each slot in `trigger`; returns the word that was published and the cursors the voices ended at. */
async function block(rig: MachineRig, order: number[], trigger: number[]) {
  const cursors: Record<number, number> = {};
  for (const slot of order) {
    rig.use(slot);
    if (trigger.includes(slot)) rig.trigger();
    const b = await rig.block('friendly', [[rig.built.state + slot * rig.built.stride, 6], [rig.built.data._dk_playhead!, 1]]);
    expect(b.returned && !b.faults && b.foreign.length === 0, `slot ${slot} returned cleanly`).toBe(true);
    cursors[slot] = b.extra[0]![CURSOR]!;
    cursors[-1] = b.extra[1]![0]!; // the word after this call: the last call's view of the block
  }
  rig.poke(nw(rig.built.data._dk_playhead!), 0); // the block tail copies the word into the record and clears it
  rig.poke(nw(rig.built.data._dk_playhead_age!), 0);
  return { word: cursors[-1]!, cursors };
}

describe('the playhead of two notes of one track (dn2)', () => {
  it('publishes the newest note, in both call orders, and the older note again after the newer one ended', async () => {
    const rig = await open();
    try {
      // a note starts in the block after its trigger (the engine sees the edge of the voice bit then), so the voice plays from the next block on
      await block(rig, [0], [0]);
      // the older note alone (the other slot is called and triggered: it plays from the next block)
      const b1 = await block(rig, [0, 1], [1]);
      expect(b1.word).toBe(word(b1.cursors[0]!));
      // the newer note starts: the older voice is called first, the newer last
      const b2 = await block(rig, [0, 1], []);
      expect(b2.cursors[0]).not.toBe(b2.cursors[1]);
      expect(b2.word).toBe(word(b2.cursors[1]!));
      // the newer voice is called first, the older last: the older one must not take the word
      const b3 = await block(rig, [1, 0], []);
      expect(b3.word).toBe(word(b3.cursors[1]!));
      expect(b3.cursors[0]).not.toBe(b3.cursors[1]);
      // the newer voice ends in this block (it is not published): the older one is published again
      const b4 = await block(rig, [0, 1], []);
      expect(b4.word).toBe(word(b4.cursors[0]!));
      // and in the other call order
      const b5 = await block(rig, [1, 0], []);
      expect(b5.word).toBe(word(b5.cursors[0]!));
    } finally {
      await rig.close();
    }
  });
});
