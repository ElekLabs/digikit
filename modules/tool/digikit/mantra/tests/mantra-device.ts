import { createServiceClient, type ServiceClient } from '@digi/module-ui';
import { deviceQueryChannel } from '@digi/workbench-core/module-ui/device-queries.ts';
import { scheduledTurns } from '@digi/test-support';
import { expect } from 'vitest';
import { panelLedIndex } from '@digi/regression/runtime/device-data.ts';
import { hasTrig, patternFlags, selectTrackFreeAt } from '@digi/regression/runtime/pattern-flags.ts';
import { setPatternLength } from '@digi/regression/runtime/sequencer-song.ts';
import { topChanged } from '@digi/regression/runtime/ui.ts';
import type { CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { compile, type ParamDecl } from '../../../../../packages/script-lang/src/index.ts';
import { Mantra } from '../workbench/gen/mantra_pb.js';

/** Shared code of the mantra device tests: queries, trigs from the panel and Freeze. */
/** The track the tests use by default: track 1 (number 0). */
export const TRACK = 0;
const STATE_ASKS = 40;
/** The tracks in one `GetTracks` reply (mantra.proto). */
const TRACKS_A_PAGE = 8;
/** The first track of the `GetTracks` reply that has `track`. */
export const pageOf = (track: number): number => track - (track % TRACKS_A_PAGE);
/** The value of a query answer. A failed call fails the test. */
export function answer<T>(out: { ok: true; value: T } | { ok: false; error: unknown }): T {
  if (!out.ok) throw new Error(`a Mantra query failed: ${JSON.stringify(out.error)}`);
  return out.value;
}

/** The params of a shipped script, as its file declares them. */
function paramsOf(name: string): readonly ParamDecl[] {
  const compiled = compile(readFileSync(join(import.meta.dirname, `../scripts/${name}.gen`), 'utf8'));
  if (!compiled.ok) throw new Error(compiled.diagnostics[0]!.message);
  return compiled.params;
}

/** The places of a bar in the order that gravity adds them with its default map (four on the floor). */
const DOWNBEATS = [0, 8, 4, 12, 2, 6, 10, 14, 1, 3, 5, 7, 9, 11, 13, 15];

/** The steps (from 0, below `length`) that gravity plays with its default map, in every pass. */
export function gravitySteps(density: number, length: number): number[] {
  const bars = Array.from({ length: Math.ceil(length / 16) }, (_, bar) => bar);
  return DOWNBEATS.flatMap((place) => bars.map((bar) => bar * 16 + place))
    .filter((step) => step < length)
    .slice(0, density)
    .toSorted((a, b) => a - b);
}

/**
 * Runs `use` with a client of the module's queries, as the Workbench page does.
 * The runtime is paused.
 */
export const asking = <T>(h: CardRig, rt: TestRuntime, use: (mantra: ServiceClient<typeof Mantra>) => Promise<T>): Promise<T> =>
  h.usb(rt, async (dk) => {
    const loaded = (await dk.modules()).find((m) => m.name.includes('mantra') && m.uiInstance !== undefined);
    if (!loaded) throw new Error('mantra is not loaded with a Workbench instance');
    const endpoint = dk.moduleQueries(loaded.index, loaded.uiInstance!, () => true);
    return use(createServiceClient(deviceQueryChannel(async () => endpoint), Mantra));
  });

/** `Generator.script` of the generator `name`. A write with values names it. */
export async function scriptOf(client: ServiceClient<typeof Mantra>, name: string): Promise<number> {
  for (let index = 0; ; index++) {
    const { found, generator } = answer(await client.getGenerator({ index }));
    if (!found) throw new Error(`mantra lists no generator ${name}`);
    if (generator?.name === name) return generator.script;
  }
}

/**
 * Turns `track` on with `generator` and `values`, then waits until GetState lists it as active.
 * The other params keep their defaults.
 */
export async function driveTrack(h: CardRig, rt: TestRuntime, generator: string, values: number[], track: number = TRACK): Promise<void> {
  const turnedOn = answer(
    await asking(h, rt, async (client) => {
      const seen = answer(await client.getTracks({ firstTrack: pageOf(track) }));
      const script = await scriptOf(client, generator);
      return client.setTrack({ track, on: true, generator, values, script, revision: seen.tracks.find((t) => t.track === track)!.revision });
    }),
  );
  const stored = paramsOf(generator).map((p, i) => values[i] ?? p.def);
  expect(turnedOn, 'SetTrack writes the track').toMatchObject({ changed: false, track: { track, on: true, generator, values: stored } });
  let driven = false;
  for (let ask = 0; ask < STATE_ASKS && !driven; ask++) {
    const state = answer(await asking(h, rt, (client) => client.getState({})));
    driven = state.driven.some((d) => d.track === track);
  }
  expect(driven, 'GetState lists the track as driven').toBe(true);
}

/** The steps below `length` that play in `mask`. */
export const stepsOf = (mask: Uint8Array, length: number): number[] => Array.from({ length }, (_, step) => step).filter((step) => ((mask[step >> 3]! >> (step & 7)) & 1) === 1);

const OFF = 0x01;
const WITHIN = { withinMs: 60_000, intervalMs: 20 } as const;

/** Waits until the LED of the key `name` is lit, or dark: the end of a tap. */
export function ledIs(h: CardRig, rt: TestRuntime, name: string, on: boolean) {
  const state = async (): Promise<number> => parseInt((await rt.session.leds()).leds.slice(2 * panelLedIndex(h.device, name), 2 * panelLedIndex(h.device, name) + 2), 16);
  return { state, done: (v: number) => (v !== OFF) === on, what: `${name} ${on ? 'lit' : 'dark'}` };
}

/**
 * Puts trigs on the first `placed` steps of a free sound track, from the panel in grid recording.
 * The track plays `steps` steps. Returns the track and a reader of the step flag words.
 */
export async function placeTrigs(h: CardRig, rt: TestRuntime, placed: number, steps: number) {
  const track = await selectTrackFreeAt(rt, h.device, Array.from({ length: placed }, (_, s) => s));
  await rt.ui.tap('RECORD', { until: ledIs(h, rt, 'RECORD', true) });
  // Sets the track to `steps` steps. With a length for each track (Syntakt), the default is 64.
  await setPatternLength(rt, h.device, steps, track);
  const flags = () => patternFlags(rt, h.device, track, undefined, steps);
  // A trig key toggles, so each press waits for its flag word.
  for (let s = 1; s <= placed; s++) await rt.ui.tap(`TRIG ${s}`, { until: { state: async () => (await flags())[s - 1]!, done: hasTrig, what: `step ${s - 1} holds a trig`, ...WITHIN } });
  await rt.ui.tap('RECORD', { until: ledIs(h, rt, 'RECORD', false) });
  return { track, flags };
}

/** Freeze from the device page: TRK + PAGE, then FUNC and encoder A left until `frozen`. */
export async function freezeFromPage(rt: TestRuntime, flags: () => Promise<number[]>, frozen: (flags: number[]) => boolean): Promise<void> {
  await rt.ui.tap('PAGE', { held: 'TRK', until: { stack: topChanged, what: 'the mantra page opened' } });
  // The inputs arrive in order, so FUNC is down before the turn.
  await rt.session.client.inputButton(rt.session.key('FUNC'), true);
  // The wait ends on the whole pattern, as the setters run one step at a time.
  // A resting knob ignores its first counts, so the turn goes on until the Freeze shows.
  await scheduledTurns(rt.session, rt.clock).turnUntil('ENC A', flags, frozen, -4);
  await rt.session.client.inputButton(rt.session.key('FUNC'), false);
}

/** Waits until GetState no longer lists `track`, and returns the last state. */
export async function untilReleased(h: CardRig, rt: TestRuntime, track: number = TRACK) {
  let state = answer(await asking(h, rt, (client) => client.getState({})));
  for (let ask = 0; ask < STATE_ASKS && state.driven.some((d) => d.track === track); ask++) state = answer(await asking(h, rt, (client) => client.getState({})));
  return state;
}
