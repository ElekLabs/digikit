import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { encoder, oledPng, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { selectDynamicMachine } from './wave-support.ts';

// jrs/wave on the DT2 1.17 emulator: the envelope view of page 2 (src/wave_env.c). What only the firmware shows: H switches the page's
// view and the page-local controls take the turns of A, B, C, E, F and G. The frames are written to out/runs/wave/. The words do not
// reach the DSP on this branch (docs/plans/machine-page-words.md); the envelope itself is played on the rig (tests/motion.rig.test.ts).
runtimeTests(
  'WAVE: the envelope view of page 2 edits the envelope words',
  async (runtime) => {
    const { session } = runtime;
    const artifacts = liveArtifacts(session, 'wave-env');
    const ui = panelKeys(runtime);
    await installWithDebug(runtime, 'jrs/wave', 'test/track-select', 'test/stock-pool');
    await selectDynamicMachine(runtime, artifacts);
    await ui.settle(2500);
    const shots = path.join(repoRoot(), 'out/runs/wave');
    mkdirSync(shots, { recursive: true });
    const view = async (name: string) => {
      const fb = await session.client.framebufferGet({ data: true, hash: true });
      writeFileSync(path.join(shots, `${name}.png`), oledPng(Uint8Array.from(Buffer.from(fb.data_b64 ?? '', 'base64'))));
      return fb.sha256 ?? '';
    };
    const turn = async (name: string, detents: number): Promise<void> => {
      await session.client.inputTurn(encoder(name), detents);
      await ui.settle(200);
    };
    await ui.tap('SRC', 600);
    const tables = await view('env-tables');
    await turn('ENC H', 1); // the envelope view
    const rest = await view('env-rest');
    expect(rest, 'H shows the envelope').not.toBe(tables);
    await turn('ENC A', 40); // ATK
    await turn('ENC B', -20); // DEC
    await turn('ENC C', 80); // SUS
    await turn('ENC E', 30); // REL
    await turn('ENC F', 40); // AMT
    await turn('ENC G', 3); // DEST: one step
    expect(await view('env-set'), 'the six controls redraw the view').not.toBe(rest);
    await turn('ENC H', -1);
    expect(await view('env-tables-again'), 'H goes back to the tables').toBe(tables);
    await session.expectNoFault('wave env');
  },
  { dsp: 'sharc', devices: ['dt2'] },
);
