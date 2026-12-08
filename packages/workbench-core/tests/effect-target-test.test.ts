import { beforeEach, describe, expect, it, vi } from 'vitest';
import { parseTargetScenario } from '../src/audition/target-scenario.ts';
import { runEffectTargetTest } from '../src/audition/effect-target-test.ts';
import type { EffectTake } from '../src/audition/capture.ts';

vi.mock('@digi/dk-session', async (original) => ({
  ...(await original<typeof import('@digi/dk-session')>()),
  parseSoftwareVersion: () => '1.17',
  RuntimeEvents: class {
    async listen() {}
    async tryUntil() {}
  },
}));
vi.mock('../src/calibration/effects.ts', () => ({
  sessionEffects: () => async () => ({ module: 'digikit/delay', route: 'send', row: 8 }),
}));
const wetTake = vi.hoisted(() => ({ run: async () => ({}) as unknown }));
vi.mock('../src/audition/capture.ts', () => ({ captureEffectTake: () => wetTake.run() }));

const SEND_WORD = 26;
const PARAM_WORD = 40;
const SEND_ENCODER = 3;
const PARAM_ENCODER = 2;

/** A target on fakes: two words (the FX send and a Sound word) moved by their encoders, one observer at a time, as the firmware has it. */
function target({ failStartOn }: { failStartOn?: number } = {}) {
  const words = new Map([
    [SEND_WORD, 10],
    [PARAM_WORD, 2],
  ]);
  const state = {
    generation: 0,
    next: 0,
    word: 0,
    starts: 0,
    stops: [] as number[],
    armedAtEnd: () => state.generation,
  };
  let time = 0;
  const session = {
    clock: {
      now: async () => time,
      pause: async (ms: number) => {
        time += ms;
      },
    },
    info: async () => ({ port: 'rigdev-1.17', log_sink: true, safe_mode: false, fw_id: 'fw', image_id: 'img' }),
    rpc: async () => new Uint8Array(),
    remoteState: async () => ({ enabled: true }),
    modules: async () => [{ name: 'digikit/delay', effects: [{ running: 2, row: 8 }] }],
    logConfig: async () => ({ level: 2, modules: [0xff] }),
    setLogConfig: async () => ({}),
    probeParameter: async () => ({ supported: true, generation: state.generation }),
    startParameterObserver: async (key: { word: number }) => {
      if (++state.starts === failStartOn) throw new Error('ParameterObserverUnsupported: restart refused');
      state.word = key.word;
      state.generation = ++state.next;
      return { supported: true, generation: state.generation };
    },
    parameterObserver: async () => ({
      supported: true,
      generation: state.generation,
      value: Math.round(words.get(state.word)!) << 8,
    }),
    stopParameterObserver: async (generation: number) => {
      state.stops.push(generation);
      if (generation === state.generation) state.generation = 0;
    },
    remoteTurnOnce: async (encoder: number, detents: number) => {
      const word = encoder === SEND_ENCODER ? SEND_WORD : PARAM_WORD;
      // a quarter of a unit per detent, as the firmware's encoder
      words.set(word, Math.max(0, Math.min(127, words.get(word)! + detents / 4)));
      return detents;
    },
  };
  return { session, state, words };
}

const take = {
  pcm: new ArrayBuffer(8),
  sampleRate: 48_000,
  source: { kind: 'emulator' },
  port: 'target',
  module: 'digikit/delay',
  fw_id: 'fw',
  image_id: 'img',
  route: 'send',
  row: 8,
} as unknown as EffectTake;
const scenario = (steps: string) =>
  parseTargetScenario(
    `version = 1\nname = "t"\nmodule = "digikit/delay"\n${steps}` +
      '[[steps]]\naction = "check"\ntake = "wet"\nkind = "peak"\nmax = 0.9\n' +
      '[[steps]]\naction = "check"\ntake = "wet"\nkind = "band-change"\nother = "dry"\nmin_time_variation_db = 1.0\n',
  );
const verify = '[[steps]]\naction = "verify-effect"\nroute = "send"\n';
const setParam = `[[steps]]\naction = "set-param"\ntrack = 1\nencoder = ${PARAM_ENCODER}\nword = ${PARAM_WORD}\nvalue = 6\n`;
const setSend = (take: string, value: number) =>
  `[[steps]]\naction = "set-send"\ntrack = 1\nvalue = ${value}\n[[steps]]\naction = "capture"\ntake = "${take}"\n`;

function run(text: string, fake: ReturnType<typeof target>) {
  return runEffectTargetTest(scenario(text), {
    binding: {
      check: () => {},
      session: async () => fake.session as never,
      beforeLeave: () => () => {},
      target: { kind: 'emulator' },
    } as never,
    capture: {} as never,
    source: { kind: 'emulator' } as never,
    devices: {
      devices: [{ id: 'rigdev', fxSendWords: [SEND_WORD], acceptance: { firmware: '1.17' }, midi: {} }],
    } as never,
    checkTakes: async (checks) => checks.map(() => ({ pass: true, evidence: {}, error: null })),
    controls: () => ({ trigger: 1, sendEncoder: SEND_ENCODER }),
  });
}

describe('the observer lease of a target test', () => {
  beforeEach(() => {
    wetTake.run = async () => take;
  });

  it('moves to the Sound word and back, so the next set-send reads and the lease ends clean', async () => {
    const fake = target();
    const result = await run(verify + setParam + setSend('dry', 0) + setSend('wet', 20), fake);
    expect(result.steps.filter((s) => s.outcome === 'fail').map((s) => s.error)).toEqual([]);
    expect(result.outcome).toBe('pass');
    expect(Math.round(fake.words.get(PARAM_WORD)!)).toBe(6);
    expect(result.restoration).toEqual({ initial: 10, observed: 10 });
    // every generation started was stopped exactly once, nothing stays armed
    expect(fake.state.stops).toEqual([1, 2, 3]);
    expect(fake.state.generation).toBe(0);
  });

  it('restores the send word after a set-param that follows the wet capture', async () => {
    const fake = target();
    const result = await run(verify + setSend('dry', 0) + setSend('wet', 20) + setParam, fake);
    expect(result.steps.filter((s) => s.outcome === 'fail').map((s) => s.error)).toEqual([]);
    expect(result.outcome).toBe('pass');
    expect(result.restoration).toEqual({ initial: 10, observed: 10 });
    expect(Math.round(fake.words.get(SEND_WORD)!)).toBe(10);
    expect(fake.state.generation).toBe(0);
  });

  it('keeps the set-param error when the send observer cannot be started again', async () => {
    const fake = target({ failStartOn: 3 });
    // the encoder takes the turns but the word never moves
    fake.session.remoteTurnOnce = async () => 0;
    const result = await run(verify + setParam + setSend('dry', 0) + setSend('wet', 20), fake);
    const failed = result.steps.find((s) => s.outcome === 'fail');
    expect(failed?.error).toMatch(/did not change|Sound word/);
    expect(failed?.error).not.toMatch(/restart refused/);
    expect(fake.state.generation).toBe(0);
  });
});
