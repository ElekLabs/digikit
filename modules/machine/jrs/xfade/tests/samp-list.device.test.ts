import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { button, oledPng, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { selectDynamicMachine, trackApi, wav } from './xfade-support.ts';

// jrs/xfade on the DT2 1.17 emulator: the SAMP list (src/samp_list.c), the stock SAMP flow of manual 9.7 over the module's pool. A click on D opens
// the list on the track's SAMP; DOWN moves the outline; YES sets SAMP to the outlined slot and closes; NO closes and changes nothing; FUNC + YES
// hands the outlined slot to the SDK picker (its slot list, the way to the +Drive browser). What only the firmware shows: the module screen takes
// the keys over the page, and dk_param_set from it reaches the track's SAMP word (word 5 of `_dv_params`, read while TRIG 1 holds a voice).
// Which view is on top is read as a screen hash only; the frames are written to out/runs/devtest/.
const FOLDER = 'xfadesl';

runtimeTests(
  'XFADE: the SAMP list selects a pool slot with YES and leaves it with NO',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'xfade-samp-list');
    const api = trackApi(runtime);
    const ui = panelKeys(runtime);
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    const plan = await prepareRuntimePlan(session, artifacts, ['_dv_params']);
    await selectDynamicMachine(runtime, artifacts);
    await ui.settle(2500);

    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    const file = prepareUpload(sample, 'a.wav', wav(1, [440, 660]));
    await backend.put(FOLDER, file);
    expect(await api.select(`/${FOLDER}/a`, 0), 'the sample takes pool entry 0').toBe(0);
    expect((await api.settle(0)).state, 'entry 0 is ready').toBe(3);

    const shots = path.join(repoRoot(), 'out/runs/devtest');
    mkdirSync(shots, { recursive: true });
    const view = async (name?: string) => {
      const fb = await session.client.framebufferGet({ data: true, hash: true });
      if (name) writeFileSync(path.join(shots, `xfade-samp-${name}.png`), oledPng(Uint8Array.from(Buffer.from(fb.data_b64 ?? '', 'base64'))));
      return fb.sha256 ?? '';
    };
    /** SAMP of track 1 (word 5 of `_dv_params`): rewritten only while a voice renders, so TRIG 1 is held for the read. */
    const samp = async () => {
      await session.client.inputButton(button('TRIG 1'), true);
      try {
        await ui.settle(300);
        const peek = await memory(session).dsp(planSymbol(plan, '_dv_params'), 24);
        expect(peek.unknown, 'the SAMP word is readable while a voice renders').toBe(0);
        return Buffer.from(peek.hex, 'hex').readUInt32LE(20) >> 8;
      } finally {
        await session.client.inputButton(button('TRIG 1'), false);
        await ui.settle(300);
      }
    };

    const page = await view('page');
    expect(await samp(), 'SAMP starts at slot 0').toBe(0);

    // A click opens the list; DOWN twice outlines slot 2; YES selects it and closes the list.
    await ui.tap('PUSH D', 600);
    const list = await view('list');
    expect(list, 'the click opens the list over the page').not.toBe(page);
    await ui.tap('DOWN', 150);
    await ui.tap('DOWN', 150);
    await view('list-outlined');
    await ui.tap('YES', 800);
    expect(await view(), 'YES closes the list').not.toBe(list);
    expect(await samp(), 'YES set SAMP to the outlined slot').toBe(2);

    // NO leaves the list and changes nothing.
    await ui.tap('PUSH D', 600);
    expect(await view(), 'the list opens again').not.toBe(page);
    await ui.tap('UP', 150);
    await ui.tap('NO', 800);
    expect(await samp(), 'NO changed nothing').toBe(2);

    // FUNC + YES hands the outlined slot to the picker: another view than the list and the page; NO closes it.
    await ui.tap('PUSH D', 600);
    const list2 = await view();
    await ui.chord('FUNC', 'YES');
    await ui.settle(800);
    const picker = await view('picker');
    expect(picker, 'FUNC + YES leaves the SAMP list').not.toBe(list2);
    for (let i = 0; i < 3; i++) await ui.tap('NO', 400);
    expect(await samp(), 'leaving the picker changed nothing').toBe(2);
    record(artifacts, 'samp-list', { page, list, list2, picker });
    await session.expectNoFault('samp list');
  },
  { dsp: 'sharc', devices: ['dt2'] },
);
