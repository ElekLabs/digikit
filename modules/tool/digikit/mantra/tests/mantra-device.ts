import { createServiceClient, type ServiceClient } from '@digi/module-ui';
import { deviceQueryChannel } from '@digi/workbench-core/module-ui/device-queries.ts';
import { expect } from 'vitest';
import type { CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { generators } from '../workbench/gen/generators.ts';
import { Mantra } from '../workbench/gen/mantra_pb.js';

/** What the device tests of mantra share: the module's queries over the USB session with the client code the Workbench page uses, and turning a track on through them. */
/** The 0-based track mantra drives by default in these tests: track 1 of the pattern. */
export const TRACK = 0;
const STATE_ASKS = 40;
/** The tracks `GetTracks` answers for a page (mantra.proto). */
const TRACKS_A_PAGE = 8;
/** The first track of the page of `GetTracks` that holds `track`. */
export const pageOf = (track: number): number => track - (track % TRACKS_A_PAGE);
/** The value of an answer of the module; a failed call fails the test. */
export function answer<T>(out: { ok: true; value: T } | { ok: false; error: unknown }): T {
  if (!out.ok) throw new Error(`a Mantra query failed: ${JSON.stringify(out.error)}`);
  return out.value;
}

/** The gravity parameter after density, at its declared default (the map: four on the floor). */
export const gravityVariant = (): number => generators.find((g) => g.name === 'gravity')!.params[1].default;

/** Runs `use` with the client of the loaded module's queries, the same `createServiceClient` over `deviceQueryChannel` that the Workbench builds for its page (the runtime is paused). */
export const asking = <T>(h: CardRig, rt: TestRuntime, use: (mantra: ServiceClient<typeof Mantra>) => Promise<T>): Promise<T> =>
  h.usb(rt, async (dk) => {
    const loaded = (await dk.modules()).find((m) => m.name.includes('mantra') && m.uiInstance !== undefined);
    if (!loaded) throw new Error('mantra is not loaded with a Workbench instance');
    const endpoint = dk.moduleQueries(loaded.index, loaded.uiInstance!, () => true);
    return use(createServiceClient(deviceQueryChannel(async () => endpoint), Mantra));
  });

/** Turns `track` on with gravity at `density` through the module's queries and waits until GetState lists it as driven (a bounded number of calls, each a step of emulated time). */
export async function driveTrack(h: CardRig, rt: TestRuntime, density: number, track: number = TRACK): Promise<void> {
  const turnedOn = answer(
    await asking(h, rt, async (client) => {
      const seen = answer(await client.getTracks({ firstTrack: pageOf(track) }));
      return client.setTrack({ track, on: true, generator: 'gravity', values: [density], revision: seen.tracks.find((t) => t.track === track)!.revision });
    }),
  );
  expect(turnedOn, 'SetTrack writes the track').toMatchObject({ changed: false, track: { track, on: true, generator: 'gravity', values: [density, gravityVariant()] } });
  let driven = false;
  for (let ask = 0; ask < STATE_ASKS && !driven; ask++) {
    const state = answer(await asking(h, rt, (client) => client.getState({})));
    driven = state.driven.some((d) => d.track === track);
  }
  expect(driven, 'GetState lists the track as driven').toBe(true);
}

/** Waits until GetState no longer lists `track` as driven (a bounded number of calls, each a step of emulated time) and returns the last state. */
export async function untilReleased(h: CardRig, rt: TestRuntime, track: number = TRACK) {
  let state = answer(await asking(h, rt, (client) => client.getState({})));
  for (let ask = 0; ask < STATE_ASKS && state.driven.some((d) => d.track === track); ask++) state = answer(await asking(h, rt, (client) => client.getState({})));
  return state;
}
