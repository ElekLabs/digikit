import path from 'node:path';
import { expect } from 'vitest';
import { servicePath } from '@digi/regression/runtime/service-files.ts';
import { modulePath } from '@digi/workbench-core/modules/module-path.ts';
import { RATE, captureNote, expectSplitPair, onset, until } from './shot-support.ts';
import { dn2Tests, type Dn2 } from './shot-dn2-support.ts';

// DN2 OS 1.12: the code of the samples service, which holds the DDR pool and the DSP receiver, is freed while SHOT sounds and while a sample loads. The
// DSP's block tail and LP0 interrupt reach the receiver only through two slots of core/dsp-link, which are zeroed before the code is freed; this is
// the firmware fact the test holds: the DSP goes on, the receiver loaded next takes the open port over, and a sample loads and sounds again. A live
// reload of a service with a DSP part is refused by the core (`E_BOOT_ONLY`: a restart reloads it), so the code is freed by an unload.

const E_BOOT_ONLY = -45;
const SHOT = modulePath('digikit/shot', 'Machines');
const SELECT = modulePath('test/track-select', 'Tools');

dn2Tests('DN2 samples service unload and load: while a voice sounds and while a sample loads', 'shot-pool-reload', ['a', 'q', 'x'], async (c: Dn2) => {
  const { runtime, session, dk, api, settle, log, phase, file, artifacts, pool, dspWords, expectNoNewFault } = c;
  /** The word of the slot `memory_page` (the sixth of the slot block): what the LP0 interrupt jumps to; 0 while no receiver is loaded. */
  const slot = async () => (await dspWords('_dl_slots', 1, 5))[0]!;
  const load = async (name: string) => {
    expect(await api.select(file(name), 0), `select ${name}`).toBe(0);
    expect((await settle(0)).state, `${name} is ready`).toBe(3);
  };
  /** Take the modules that need the service down, so that it leaves with them, and load them again. */
  const replace = async (where: string) => {
    expect(await dk.reloadAndWait(servicePath('samples')), `a reload ${where} is refused`).toEqual({ result: E_BOOT_ONLY, unloaded: false });
    for (const store of [SHOT, SELECT]) expect((await dk.unloadAndWait(store)).result, `unload ${store} ${where}`).toBe(0);
    expect(await slot(), `the slot ${where}, the service gone`).toBe(0);
    await expectNoNewFault(`${where}, unloaded`);
    for (const store of [SHOT, SELECT]) expect((await dk.loadAndWait(store)).result, `load ${store} ${where}`).toBe(0);
    await expect.poll(slot, { interval: 60, timeout: 60_000, message: `the slot ${where}, loaded again` }).not.toBe(0);
    await expectNoNewFault(`${where}, loaded again`);
    expect((await pool()).status, `the receiver ${where}`).toBe(1);
  };
  /** Load `name` and play it: its two tones are in the output. */
  const sounds = async (name: string, left: number, right: number) => {
    await load(name);
    const cap = await captureNote(runtime, path.join(artifacts, `${name}-after.wav`), async (clock) => {
      await until(clock, (await clock()) + 0.8 * RATE);
    });
    const o = onset(cap);
    expect(o, `${name} is audible`).toBeGreaterThanOrEqual(0);
    expectSplitPair(name, cap, o + 4800, o + 0.5 * RATE, left, right);
  };

  await phase('while-sounding', async () => {
    await load('a');
    await session.client.inputButton(session.key('TRIG 1'), true);
    try {
      await replace('while a sample sounds');
    } finally {
      await session.client.inputButton(session.key('TRIG 1'), false);
    }
    log.afterSounding = await api.status(0);
    await sounds('x', 550, 770);
  });

  await phase('while-loading', async () => {
    const before = await pool();
    expect(await api.select(file('q'), 0), 'select q').toBe(0);
    await expect
      .poll(async () => (await api.status(0)).state, { interval: 60, timeout: 60_000 })
      .toBe(2);
    await replace('while a sample loads');
    const after = await api.status(0);
    log.afterLoading = { status: after, pagesBefore: before.pages, pagesAfter: (await pool()).pages };
    // the load ended with the reload: the slot never shows a part of the file as ready
    if (after.state === 3) expect(after.frames, 'ready means whole').toBe(c.fixtures.q!.frames);
    await sounds('a', 440, 660);
  });
});
