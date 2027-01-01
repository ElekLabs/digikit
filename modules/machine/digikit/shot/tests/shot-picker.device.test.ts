import { selectDynamicMachine } from '@digi/regression/runtime/flows/dynamic-machine.ts';
import { expectNoRefusedCalls } from '@digi/regression/runtime/service-symbols.ts';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { encoder, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { closeToMain } from '@digi/regression/runtime/menu-cursor.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { stackChanged } from '@digi/regression/runtime/ui.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { RATE, trackApi, wav } from './shot-support.ts';

// DT2 1.17 and DN2 1.12: the glue of digikit/shot with the shared sample picker (docs/design/sample-picker.md): a click on knob D (SMP) opens shot's slot list;
// YES on an empty slot, a folder and a file loads the file into that pool slot and sets SMP; YES on a filled slot selects it (no load); RIGHT, REPLACE opens the
// browser on that slot's file; a TRIG pressed inside the chooser reaches no step and the pick sets SMP; NO goes
// back to the page; a press with a turn opens no list. The picker logic (order, levels, the cursor on the SMP slot and on a slot's file, NO up to the list) is tested once, in runtime/platform/ui/host/tests/picker.rs;
// this test is the only one that runs the real hooks (the page click, `smp_pick`, the keys). State comes from the pool API (`sample_pool_status`) and
// SMP (the stock word the setter writes, read from the sound object); a view opening or closing is read from the view stack. The fixed waits left are those with nothing to read (the card listing, a side panel, a press with a turn). It runs on link: shot's DSP part is part of its pack, and with no DSP at all (zero) the load fails with E_DSP_XFER (-35); link
// acknowledges the code channel and the pool pages, which is all the load needs. No PCM and no DSP-written word is read.
// On the DN2, whose samples are the digikit store and whose pool is the DDR range, the flow goes on: the project is saved and loaded, which brings SMP
// back, and after a restart the pool holds the picked files again (from shot's settings).

const FOLDER = 'KICKS';

async function flow(runtime: Parameters<Parameters<typeof runtimeTests>[1]>[0]) {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'shot-picker');
    const device = session.options.device as 'dt2' | 'dn2';
    // a device whose pool is the DDR range reads its samples from the digikit store; the other borrows the stock pool
    const ownPool = deviceProfile(device).capabilities!.sample_pool === 'ddr';
    const api = trackApi(runtime);
    const ui = panelKeys(runtime);
    try {
      await installWithDebug(runtime, 'digikit/shot', 'test/track-select', ...(ownPool ? [] : ['test/stock-pool']));
      const plan = await prepareRuntimePlan(session, artifacts, []);
      await selectDynamicMachine(runtime, artifacts);
      await ui.settle(2500);

      const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
      const backend = openSamples(ownPool ? 'digikit' : 'stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
      await backend.mkdir(FOLDER);
      // K2 is shorter than K1: the frames of a slot tell which of the two it holds.
      for (const [name, seconds, tones] of [
        ['K1.wav', 3, [440, 660]],
        ['K2.wav', 2, [330, 495]],
      ] as const) {
        // K1 of the DDR pool is mono, so that the flow loads one file of each kind
        const file = prepareUpload(sample, name, wav(seconds, ownPool && name === 'K1.wav' ? [tones[0]!] : [...tones]));
        await backend.put(FOLDER, file);
        expect((await backend.verify(FOLDER, file)).ok, `${name} verifies on the card`).toBe(true);
      }

      // Navigation only: the browser lists folders first, then names without case (row 0 is "..").
      const rank = (e: { name: string; kind: string }) => [e.kind === 'folder' ? 0 : 1, e.name.toLowerCase()] as const;
      const order = async (dir: string) =>
        (await backend.list(dir)).toSorted((a, b) => {
          const [ka, na] = rank(a);
          const [kb, nb] = rank(b);
          return ka - kb || (na < nb ? -1 : na > nb ? 1 : 0);
        });
      const root = await order('');
      const inFolder = await order(FOLDER); // the file list of KICKS; the last step adds a file and refreshes it
      const folderRow = 1 + root.findIndex((e) => e.name === FOLDER);
      const fileRow = (name: string) => 1 + inFolder.findIndex((e) => e.name === name);
      expect(folderRow).toBeGreaterThan(0);
      expect(fileRow('K1')).toBeGreaterThan(0);
      expect(fileRow('K2')).toBeGreaterThan(1);
      const move = async (key: 'UP' | 'DOWN', n: number) => {
        for (let i = 0; i < n; i++) await ui.tap(key);
      };

      expect((await api.status(0)).state, 'pool slot 0 starts unused').toBe(0);
      expect((await api.status(1)).state, 'pool slot 1 starts unused').toBe(0);

      /** SMP of track 1 as the sound object stores it: the word a pick (`dk_param_turn`) writes (a held TRK, FUNC or PAGE refuses it, so the base word stays). */
      const smpWord = deviceProfile(device).adapter!.machine!.param_slots![0]!;
      const smp = async () => (await storedKnobWord(runtime, device, 1, smpWord)) >> 8;
      /** Press D, turn `name` once, release D. */
      const pressTurn = async (name: 'ENC D' | 'ENC C') => {
        await session.client.inputButton(session.key('PUSH D'), true);
        try {
          await ui.settle(100);
          await session.client.inputTurn(encoder(name), 1);
          await ui.settle(200);
        } finally {
          await session.client.inputButton(session.key('PUSH D'), false);
        }
        await ui.settle(1500);
      };
      const depth = async () => (await runtime.ui.stack()).length;
      const pageDepth = await depth();
      /** The click on SMP: ends when the slot list is on the view stack. */
      const openList = () => runtime.ui.tap('PUSH D', { until: { stack: (now) => now.length === pageDepth + 1, what: 'the click opens the slot list' } });
      /** Click SMP, cursor to `slot`, YES on an empty slot or RIGHT, REPLACE on a filled one (the browser opens in the root, or in the folder an earlier load left it
       * in, or in the folder of the file the slot holds), then the file `name` of KICKS with YES, which ends when `picked` holds. `hold` keeps TRIG 1 down for that last YES and its wait. */
      const loadSlot = async (slot: number, name: string, inRoot: boolean, hold = false, replace = false, picked?: () => Promise<boolean>) => {
        await openList();
        await move('UP', 20);
        await move('DOWN', slot);
        if (replace) await ui.tap('RIGHT', 600);
        await ui.tap('YES', 1500);
        if (inRoot) {
          await move('UP', root.length + 3);
          await move('DOWN', folderRow);
          await ui.tap('YES', 1500);
        }
        await move('UP', inFolder.length + 3);
        await move('DOWN', fileRow(name));
        if (hold) await session.client.inputButton(session.key('TRIG 1'), true);
        try {
          // the list and the browser close in one step, and the machine writes SMP when they are gone
          await runtime.ui.tap('YES', {
            until: {
              state: picked ?? (async () => (await depth()) === pageDepth && (await smp()) === slot),
              done: (ok: boolean) => ok,
              what: `the pick of ${name} sets SMP to slot ${slot} and closes the list and the browser`,
              withinMs: 30_000,
            },
          });
        } finally {
          if (hold) await session.client.inputButton(session.key('TRIG 1'), false);
        }
      };

      // A click opens the slot list; NO goes back to the page.
      await openList();
      await runtime.ui.tap('NO', { until: { stack: (now) => now.length === pageDepth, what: 'NO closes the slot list' } });

      // Slot 0 gets K1: loaded, SMP 0, the flow closed to the page.
      await loadSlot(0, 'K1', true);
      const ready0 = await api.settle(0);
      expect(ready0.state, 'slot 0 is READY').toBe(3);
      expect(ready0.channels).toBe(ownPool ? 1 : 2);
      expect(ready0.rate).toBe(RATE);
      expect(await smp(), 'SMP is slot 0').toBe(0);

      // Slot 1 gets K2: SMP follows.
      await loadSlot(1, 'K2', false);
      const ready1 = await api.settle(1);
      expect(ready1.state, 'slot 1 is READY').toBe(3);
      expect(await smp(), 'SMP is slot 1').toBe(1);

      // YES on a filled slot selects it: SMP changes, the page is back, nothing loads again.
      const before1 = await api.status(1);
      await openList();
      await move('UP', 20);
      await runtime.ui.tap('YES', { until: { stack: stackChanged, what: 'the list closes on YES' } });
      expect(await smp(), 'YES on the filled slot 0 selected it').toBe(0);
      expect(await depth(), 'the list is closed: the page is back').toBe(pageDepth);
      expect((await api.status(0)).token, 'selecting loaded nothing').toBe(ready0.token);
      expect((await api.status(1)).token, 'slot 1 is untouched').toBe(before1.token);

      // RIGHT, REPLACE on a filled slot opens the browser on its file; the new file replaces it.
      await loadSlot(0, 'K2', false, false, true);
      const replaced = await pollEmulated(session, () => api.status(0), (st) => st.state === 3 && st.token !== ready0.token, {
        emulatedMs: 20_000,
        message: 'slot 0 holds the replacing file',
      });
      expect(replaced.state, 'slot 0 is READY again').toBe(3);
      expect(replaced.token, 'slot 0 holds a new file').not.toBe(ready0.token);
      expect(await smp(), 'SMP is slot 0').toBe(0);
      expect(replaced.frames, 'K2 is shorter than K1').toBeLessThan(ready0.frames);

      // TRIG 1 pressed inside the chooser: the full-screen view stops the press (the sequencer never sees it), so the pick writes the base SMP of slot 1. (Only TRK, FUNC and PAGE refuse the write.)
      await loadSlot(1, 'K1', false, true, true); // REPLACE on slot 1: the browser opens in KICKS, on K2
      const held = await pollEmulated(session, () => api.status(1), (st) => st.state === 3 && st.token !== ready1.token, {
        emulatedMs: 20_000,
        message: 'slot 1 holds the file picked with TRIG 1 held',
      });
      expect(held.token, 'the file loaded into slot 1').not.toBe(ready1.token);
      expect(await smp(), 'the pick set SMP to slot 1 although TRIG 1 was pressed').toBe(1);

      // A press with a turn is the stock coarse step, and a turn of the unused C also cancels the click: no list opens
      // (`dkrt_page_turn` reaches `turn_input` before the native page takes the event).
      for (const name of ['ENC D', 'ENC C'] as const) {
        await pressTurn(name);
        expect(await depth(), `${name}: no slot list opened`).toBe(pageDepth);
      }

      // The largest free run of the pool (`dk_sample_pool_free`, samples 0.8.4): the pool holds two 3 s samples by now and has room for more.
      const free = await api.free();
      expect(free, 'the pool reports its largest free run in frames').toBeGreaterThan(3 * RATE);

      // A load that fails after the pick: a file that is no sample is listed and accepted by `dk_sample_pool_set`, which only queues it; the load then ends in
      // a sticky error and the picker (its flow closed long ago) opens one message, which NO dismisses and which does not come again. The text and the TOO BIG
      // case are host tests (picker.rs) and the render of the window is `test/ui-demo`; a too-big file would need more bytes than the pool holds.
      await backend.put(FOLDER, prepareUpload(sample, 'JUNK', Uint8Array.from({ length: 4096 }, (_, i) => (i * 7) & 0xff)));
      const withJunk = await order(FOLDER);
      inFolder.splice(0, inFolder.length, ...withJunk);
      const stackBefore = await runtime.ui.stack();
      // SMP is written once the list and the browser are gone: a view over the page after it is the message
      await loadSlot(2, 'JUNK', false, false, false, async () => (await smp()) === 2);
      // The message opens when the queued load ends in its error: the stack grows, and the slot's state is the error.
      await runtime.ui.wait(
        { stack: (now) => now.length > stackBefore.length, withinMs: 30_000, what: 'the load error message is on the view stack' },
        { stack: stackBefore },
      );
      expect((await api.status(2)).state, 'slot 2 ends in a load error').toBeLessThan(0);
      await runtime.ui.tap('NO', { until: { stack: stackChanged, what: 'the message closes on NO' } });
      expect(await depth(), 'a message was open and NO closed it').toBe(pageDepth);
      // Absence: the sticky error is spent, so the stack does not change again within three seconds of emulated time.
      await expect(
        runtime.ui.wait({ stack: stackChanged, withinMs: 3000, what: 'a message that does not come again' }),
      ).rejects.toThrow();

      if (ownPool) {
        const pick = async (slot: number) => {
          await openList();
          await move('UP', 20);
          await move('DOWN', slot);
          await runtime.ui.tap('YES', { until: { stack: stackChanged, what: 'the list closes on YES' } });
        };
        await pick(1);
        const saved = [await api.status(0), await api.status(1)];
        await savePanelProject(runtime);
        await closeToMain(runtime);
        await pick(0);
        expect(await smp(), 'SMP moved away from the saved slot').toBe(0);
        await loadPanelProject(runtime);
        await pollEmulated(session, smp, (v) => v === 1, { emulatedMs: 20_000, message: 'the project load brings SMP back' });
        expect((await api.status(1)).token, 'the pool kept the sample over the load').toBe(saved[1]!.token);
        await dk.restart();
        await dk.waitForBoot();
        for (const slot of [0, 1]) {
          const back = await api.settle(slot);
          expect([back.state, back.frames, back.channels], `slot ${slot} after the restart`).toEqual([3, saved[slot]!.frames, saved[slot]!.channels]);
        }
      }

      for (const m of await dk.modules()) expect(m.faults, `${m.name} faults`).toBe(0);
      await session.expectNoFault('SMP click flow');
      await expectNoRefusedCalls(runtime, plan, 'machines');
    } finally {
      try {
        record(artifacts, 'runtime-log', await dk.readLog());
      } catch {
        // The log is a diagnostic only.
      }
    }
}

const TITLE = 'SHOT: a click on SMP opens the slot list and a chosen file is loaded into that pool slot';
// The Digitakt II borrows the stock pool (the test patch set); the Digitone II is proven on the set that is flashed.
runtimeTests(TITLE, flow, { dsp: 'link', devices: ['dt2'], patchSet: 'sample-tracks' });
runtimeTests(TITLE, flow, { dsp: 'link', devices: ['dn2'], patchSet: 'device' });
