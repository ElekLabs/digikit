// Every setting of SHOT on the SHARC voice of both devices: each block returns with no value that nothing set, no load of
// sample memory outside the sample's frames, and an output within full scale.
import { MachineRig, PyRandom, machineSpec, noise, nw, openRig, publish, writePlanes } from '@digi/sharc-rig-kit';
import type { RigOpener } from '@digi/sharc-rig-kit';
import { describe, expect, it } from 'vitest';
import { describeCase, sweepCases, type Case, type Knobs } from './sweep-cases.ts';

const PLANES = [0x10000000, 0x10100000] as const; // normal-word addresses in external memory
const SAMPLE_MEMORY = 0x80000000; // the byte addresses of external memory from here
const bytesOf = (normalWord: number): number => 4 * normalWord + 0x40000000;

/** The loads of sample memory that are not inside a plane's `frames` frames. */
function loadsOutside(loads: readonly [number, number, number][], frames: number): string[] {
  const planes = PLANES.map(bytesOf);
  return loads
    .filter(([, at, width]) => at >= SAMPLE_MEMORY && !planes.some((p) => at >= p && at + width <= p + 2 * frames))
    .map(([pc, at, width]) => `load of ${width} bytes at frame ${(at - bytesOf(at < bytesOf(PLANES[1]) ? PLANES[0] : PLANES[1])) / 2} by pc 0x${pc.toString(16)}`);
}

/** The rig, with the loads of every call recorded into `loads`. */
const recording =
  (loads: [number, number, number][]): RigOpener =>
  async (setup) => {
    const { port, first } = await openRig(setup);
    return {
      first,
      port: {
        run: async (ops) => {
          const results = await port.run(ops.map((op) => ('call' in op ? { call: { ...op.call, loads: true } } : op)));
          for (const r of results) loads.push(...(r.loads ?? []));
          return results;
        },
        close: () => port.close(),
      },
    };
  };

class SharcVoice {
  private readonly loads: [number, number, number][];
  private readonly rig: MachineRig;
  private readonly frames: number;

  private constructor(rig: MachineRig, loads: [number, number, number][], frames: number) {
    this.rig = rig;
    this.loads = loads;
    this.frames = frames;
  }

  static async open(device: 'dn2' | 'dt2', frames: number, channels: 1 | 2): Promise<SharcVoice> {
    const spec = machineSpec('digikit/shot', device)!;
    const loads: [number, number, number][] = [];
    const rig = await MachineRig.open(spec, { recordStores: true, open: recording(loads) });
    const poke = (a: number, w: number) => rig.poke(a, w);
    writePlanes(poke, noise(1, frames), noise(2, frames), ...PLANES);
    publish(poke, nw(rig.built.data[spec.sampleRecords!]!), 0, frames, 48000, channels, 7, ...PLANES);
    return new SharcVoice(rig, loads, frames);
  }

  close(): Promise<void> {
    return this.rig.close();
  }

  /** A new note of the case on this voice; what it broke, or null. The voice is of no use after a halt. */
  async play(c: Case): Promise<string | null> {
    const { rig } = this;
    const set = (k: Knobs) => rig.setParams(Object.entries({ smp: 0, ...k }));
    const right = rig.built.data._gs_rbuf; // DN2's buffer of the right channel
    set(c.knobs);
    rig.trigger();
    for (let block = 0; block < c.blocks; block++) {
      const move = c.moves.find((m) => m.block === block);
      if (move) set(move.knobs);
      this.loads.length = 0;
      const b = await rig.block(undefined, right === undefined ? [] : [[right, 32]]);
      const where = `block ${block}`;
      if (!b.returned) return `${where}: ${b.halt}`;
      if (b.faults || b.foreign.length || b.contextBad.length)
        return `${where}: faults ${b.faults}, ${b.foreign.join('; ')} ${b.contextBad.join(' ')}`;
      const outside = loadsOutside(this.loads, this.frames);
      if (outside.length) return `${where}: ${outside.slice(0, 3).join('; ')}`;
      const other = right === undefined ? b.right : b.extra[0]!.map((w) => new Float32Array(new Uint32Array([w ?? 0xffffffff]).buffer)[0]!);
      // the Digitakt II's odd voice copies the left block when nothing writes the right one: right for a silent voice only
      const unwritten = rig.device === 'dt2' && other.every(Number.isNaN) && b.samples.every((x) => x === 0);
      const bad = [...b.samples, ...(unwritten ? [] : other)].find((x) => !(Math.abs(x) <= 1));
      if (bad !== undefined) return `${where}: a value of ${bad}`;
    }
    return null;
  }
}

describe.each(['dn2', 'dt2'] as const)('every setting of SHOT (%s)', (device) => {
  it('stays inside the sample and within full scale', async () => {
    const voices = new Map<string, SharcVoice>();
    const failures: string[] = [];
    let played = 0;
    try {
      for (const [at, c] of sweepCases(new PyRandom(1)).entries()) {
        const key = `${c.frames}:${c.channels}`;
        const voice = voices.get(key) ?? (await SharcVoice.open(device, c.frames, c.channels));
        voices.set(key, voice);
        const broke = await voice.play(c);
        played++;
        if (broke) {
          failures.push(`${broke}\n  ${describeCase(c, at)}`);
          voices.delete(key);
          await voice.close();
          if (failures.length >= 10) break;
        }
      }
    } finally {
      await Promise.all([...voices.values()].map((v) => v.close()));
    }
    expect(failures).toEqual([]);
    expect(played).toBeGreaterThan(900);
  });
});
