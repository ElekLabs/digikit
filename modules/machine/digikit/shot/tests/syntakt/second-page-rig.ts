import fs from 'node:fs';
import { afterAll } from 'vitest';
import { trackSetup, withViewObserver, type RuntimeEvents } from '@digi/dk-session';
import { deviceProfile, portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { seedSettingsCard } from '@digi/regression/runtime/settings-record.ts';
import { storedKnobWord, viewWatch, type ViewWatch } from '@digi/regression/runtime/machine-list.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { emulatorClock, pollUntil, waitClock, word } from '@digi/test-support';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { grid } from '@digi/regression/runtime/glyph-screen.ts';
import { initTrackSounds } from '@digi/regression/runtime/sound-init.ts';
import { enc, overlayAt } from './overlay-screen.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { storeSampleCard } from '../store-sample-card.ts';

// The set-up the second-page and SMP turn tests share: a Syntakt booted with SHOT on one or two tracks. SHOT's wave page is the second page of its SRC view (the module's second native page);
// the page logic (count per track, codes per page) is a host test of `SourcePages`, and only the firmware shows that the page key, the knob codes of the view and the multi-track
// edit follow it, so these tests read the screen and the stored knob words.

export const shot = 'digikit/shot';
const debug = 'digikit/debug';
export const device = 'st' as const;
/** Tracks (1 based) with SHOT, and one left stock. */
export const SHOT_TRACK = 3;
export const OTHER_SHOT_TRACK = 4;
export const STOCK_TRACK = 1;
/** A tap that ends when the frame shows its result: `done` reads the screen. */
export const onScreen = (rt: { session: Parameters<typeof grid>[0] }, done: (screen: boolean[][]) => boolean, what: string) =>
  ({ until: { state: () => grid(rt.session), done, what, withinMs: 10_000 } }) as const;

/** The knob position (0 based, ENC A to H) a SHOT parameter has on the stock SRC page, and the encoder its wave page binds it to (src/module.c). */
const profile = deviceProfile(device);
const slots = profile.modules!.knobs!.param_slots!;
export const POSITION = { smp: slots[0]!, start: slots[1]!, end: slots[2]!, play: slots[3]! } as const;
export const WAVE_ENCODER = { start: 4, zoom: 6, end: 7 } as const;
export { enc };

/**
 * Pool slots 0 and 1 name the store file. With `dsp: 'link'` a model stands in for the audio peer and the runtime takes SHOT down about 55 s of emulated time after the boot, when
 * its voice install has not finished (finding 242): a file on it must be shorter. 'cold' is not affected as far as seen.
 */
export function secondPageRig(name: string, wav?: Uint8Array, dsp: 'link' | 'cold' = 'link') {
  let dir: string | undefined;
  afterAll(() => {
    if (dir) fs.rmSync(dir, { recursive: true, force: true });
    handle.runtime.session.keepDiagnostics();
  });
  const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
  const shotPack = pack(shot);
  const debugPack = pack(debug);
  const handle = runtimeRig(device, name, {
    lifecycle: 'fresh',
    image: { kind: 'daemon' },
    fresh: true,
    dsp,
    safety: { policy: 'off' },
    cards: {
      async cardImage() {
        const made = await storeSampleCard(device, { prefix: 'second-page', name: 'second-page-fixture', shotPack, debugPack, ...(wav ? { wav } : {}) });
        dir = made.dir;
        // pool slots 0 and 1 name the store file, so the wave page has a sample to draw
        const hex = Buffer.from('second-page-fixture').toString('hex');
        seedSettingsCard(made.card, device, [0, 1].map((i) => [`${shot}/pool.${i}`, hex] as [string, string]));
        return made.card;
      },
    },
  }).fresh();

  /** Boots, gives SHOT to `tracks` and runs `body` with the view observer. `initSounds: false` keeps the boot's own track sounds. */
  async function withShot(
    tracks: number[],
    body: (ctx: { rt: typeof handle.runtime; events: RuntimeEvents; watch: ViewWatch; base: Parameters<Parameters<typeof withViewObserver>[2]>[0]; word: (track: number, position: number) => Promise<number> }) => Promise<void>,
    { initSounds = true }: { initSounds?: boolean } = {},
  ) {
    const rt = handle.runtime;
    const { dk, session } = rt;
    await expectRuntimeBoot(rt);
    const events: RuntimeEvents = await rt.listen({ fromBoot: true });
    const assigned = await events.until(
      'MACHINE_TYPE_ASSIGNED',
      (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'),
      { withinMs: 1000 },
    );
    const setup = trackSetup(dk, events, {
      ready: { clock: rt.clock, withinMs: 30_000 },
      runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() },
    });
    // A known sound first: the factory project's track 3 carries a random LFO on the SMP word, which moves the entry the voice plays every ~250 ms, so the voice sometimes plays entry 1 while the
    // page shows entry 0 and draws no line (measured: stored SMP 0, the peer's playhead word named entry 1). INIT TRACK SOUND clears the LFOs; the machine change below sets SHOT's defaults.
    if (initSounds) {
      await withViewObserver(dk, events, async (base, generation) => {
        await initTrackSounds(rt, device, viewWatch(dk, generation), base, tracks);
      });
    }
    for (const track of tracks) await setup.setMachine(track - 1, assigned.args[1]!);
    await withViewObserver(dk, events, async (base, generation) => {
      await body({
        rt,
        events,
        watch: viewWatch(dk, generation),
        base,
        word: async (track, position) => (await storedKnobWord(rt, device, track, position)) >> 8,
      });
    });
    for (const m of await dk.modules()) if (m.faults !== 0) throw new Error(`${m.name} has ${m.faults} faults`);
    await session.expectNoFault(name);
  }
  return { handle, withShot };
}

/**
 * The firmware's source page view, found on the main screen object: the pointer whose vtable holds the SRC key handler (`cf.page.fn.source_key`) in slot 2, as the machines
 * service tells it apart from the other pages. The view's page index (+0x90) is what the SYN key and the track switch move; the frame alone cannot tell the second page from a
 * page that is still being drawn, so the tests wait on the index and then on the frame.
 */
export async function sourceView(rt: { session: Parameters<typeof word>[0] }, mainScreen: number): Promise<{ page(): Promise<number> }> {
  const key = portAnchorAddress(device, FIRMWARE[device], 'cf.page.fn.source_key');
  const read = (at: number) => word(rt.session, at).catch(() => 0);
  const found: number[] = [];
  for (let o = -0x400; o < 0x800; o += 4) {
    const p = await read(mainScreen + o);
    if (p <= 0x40000000 || p >= 0x50000000) continue;
    const vtable = await read(p);
    if (vtable > 0x40000000 && vtable < 0x50000000 && (await read(vtable + 8)) === key) found.push(o, p);
  }
  if (found.length === 0) throw new Error('the source page view is not on the main screen object');
  return { page: () => read(found[1]! + 0x90) };
}

/** Whether the SYN page (the first page of the SRC view, the stock page with SHOT's overlay) is on the screen. */
export const overlay = (s: boolean[][]) => overlayAt(s) !== undefined;

type Rt = Parameters<Parameters<ReturnType<typeof secondPageRig>['withShot']>[1]>[0]['rt'];

export const settled = (rt: Rt, find: (s: boolean[][]) => boolean, message: string) =>
  pollUntil(rt.clock, () => grid(rt.session), find, { withinMs: 10_000, intervalMs: 250, message: () => message });

/** Presses the SYN key and waits until the firmware view shows page `n`, then until the screen holds still: a frame without the overlay alone is also a page still being drawn. */
export const pageTo = async (rt: Rt, view: Awaited<ReturnType<typeof sourceView>>, n: number) => {
  // the tests of a file share one session, so the view keeps the page the last test left
  const shown = (s: boolean[][]) => overlay(s) === (n === 0);
  if ((await view.page()) === n) return void (await settled(rt, shown, `page ${n} is drawn`));
  // measured: the firmware drops a SYN press that follows another within about 800 ms (a press 400 ms after one moves the page once, not twice)
  await waitClock(emulatorClock(rt.session), 1000); // the firmware drops a key pressed within about 800 ms of the last
  await rt.ui.tap('SYN', { until: { state: () => view.page(), done: (p) => p === n, what: `the SYN key moves the view to page ${n}`, withinMs: 10_000 } });
  await pollEmulated(rt.session, () => view.page(), (p) => p === n, { emulatedMs: 4000, message: `the SYN key moves the view to page ${n}` });
  await settled(rt, shown, `page ${n} is drawn`);
};
