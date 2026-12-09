import { describe, expect, it } from 'vitest';
import { ParamSetter, type ParamSetterPort } from '../src/audition/param-setter.ts';

/** A firmware on fakes: the parameter moves `gain` units per detent once `threshold` detents have been turned in one direction; the read-back is the rounded value. */
function firmware(start: number, { gain = 0.25, threshold = 1, accepts = true, max = 127, swallow = 0 } = {}) {
  const state = { value: start, turns: [] as number[], pending: 0, reads: 0 };
  const port: ParamSetterPort = {
    async turn(_encoder, detents) {
      state.turns.push(detents);
      if (!accepts) return 0;
      if (state.turns.length <= swallow) return detents; // the filter's lead-in: taken, nothing changed
      state.pending = Math.sign(state.pending) === Math.sign(detents) ? state.pending + detents : detents;
      if (Math.abs(state.pending) >= threshold) {
        state.value = Math.max(0, Math.min(max, state.value + state.pending * gain));
        state.pending = 0;
      }
      return detents;
    },
    async read() {
      state.reads++;
      return Math.round(state.value) << 8;
    },
    async changed() {},
    async settle() {},
  };
  return { state, port };
}

const setter = (port: ParamSetterPort, extra: Partial<ConstructorParameters<typeof ParamSetter>[1]> = {}) =>
  new ParamSetter(port, { encoder: 1, value: (raw) => raw >> 8, name: 'FX send', ...extra });
const signal = () => new AbortController().signal;

describe('ParamSetter', () => {
  it('reaches the target from below and from above and records both', async () => {
    const { state, port } = firmware(10);
    const s = setter(port);
    expect(await s.set(100, signal())).toBe(100);
    expect(Math.round(state.value)).toBe(100);
    expect(s.target).toBe(100);
    expect(s.observed).toBe(100);
    expect(await s.set(3, signal())).toBe(3);
    expect(Math.round(state.value)).toBe(3);
  });

  it('does not turn when the parameter is already there', async () => {
    const { state, port } = firmware(40);
    await setter(port).set(40, signal());
    expect(state.turns).toEqual([]);
  });

  it('turns back after an overshoot (an accelerating encoder)', async () => {
    const { state, port } = firmware(0, { gain: 0.4 });
    expect(await setter(port).set(50, signal())).toBe(50);
    expect(state.turns.some((t) => t < 0)).toBe(true);
  });

  it('gives up on an encoder that the firmware takes but that changes nothing', async () => {
    const stuck = firmware(0, { threshold: 1000 });
    await expect(setter(stuck.port, { hint: 'Check the page.' }).set(1, signal())).rejects.toThrow(
      'The encoder did not change the observed FX send. Check the page.',
    );
    // the wake allowance of twelve stationary turns; the step doubles up to 8
    expect(stuck.state.turns).toEqual([4, 4, 4, 8, 8, 8, 8, 8, 8, 8, 8, 8]);
  });

  it('does not take the firmware swallowing the first turns after idle for a dead encoder', async () => {
    const { state, port } = firmware(0, { swallow: 6 });
    expect(await setter(port).set(1, signal())).toBe(1);
    expect(state.turns.length).toBeGreaterThan(6);
  });

  it('gives up after four stationary turns once the encoder has moved', async () => {
    const { state, port } = firmware(0, { max: 3 });
    await expect(setter(port).set(10, signal())).rejects.toThrow('The encoder did not change');
    // one turn moves it to the end of its range (3), a second turn finds no change, then four stationary turns
    expect(state.turns).toEqual([8, 24, 24, 24, 24, 24]);
  });

  it('stops after the turn limit with the value it reached', async () => {
    const { state, port } = firmware(0, { gain: 0.01 });
    await expect(setter(port, { maxTurns: 3 }).set(100, signal())).rejects.toThrow('FX send reached');
    expect(state.turns).toHaveLength(3);
  });

  it('stops when the caller aborts or the guard throws, before another turn', async () => {
    const { state, port } = firmware(0);
    const abort = new AbortController();
    const s = setter(port, { check: () => state.turns.length === 1 && abort.abort(new Error('stop')) });
    await expect(s.set(120, abort.signal)).rejects.toThrow('stop');
    expect(state.turns).toHaveLength(1);
    const guarded = firmware(0);
    await expect(
      setter(guarded.port, {
        check: () => {
          throw new Error('The selected target changed.');
        },
      }).set(5, signal()),
    ).rejects.toThrow('The selected target changed.');
    expect(guarded.state.turns).toEqual([]);
  });
});
