import { expect, test } from 'vitest';
import { LOG_KIND } from '@digi/dk-session/gen_proto';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { ownCard, reach } from './ready-pair.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "the runtime's boot log read over the emulated USB opens with BOOT_START and reaches UI_FIRST in sequence order, beside the events the daemon pushes for a load",
  dsp: 'zero',
  modules: ['digikit/debug'],
  incidental: [
    {
      module: 'digikit/debug',
      reason:
        'loaded for its log: the module answers the log commands the test reads; its own behaviour is not asserted here',
    },
  ],
  plusdrive: true,
});

/**
 * Controller contract, events: the names and the order of what the tests and the app wait on. The daemon pushes `session.changed` when a
 * load installs the new session and `firmware.loaded` (ok) when it is ready, the same two in that order for a cold boot and for a restore;
 * and the guest's log, read over the emulated USB, holds BOOT_START and reaches UI_FIRST later, in increasing
 * sequence order. Firmware only: the log is the runtime's.
 */
const KINDS = ['session.changed', 'firmware.loaded', 'cpu.reset'];

cardRigs('events', { dsp: 'zero', roots: RT, symbols: [...CARD_SYMBOLS], hold: true }, (h) => {
  test('a load pushes its events in order and the boot log runs from BOOT_START to UI_FIRST', async () => {
    // the debug module is what answers the log commands
    const debug = h.mod(DEBUG_MODULE);
    const card = await ownCard(h, 'contract-card', { modules: [debug], selection: [debug.name] });
    await h.boot(card);
    await h.ready();
    const { session } = h.runtime;

    // the guest's log comes first: the protocol answers on the boot the rig made
    const log = await h.usb(h.runtime, (dk) => dk.readLog());
    const start = log.findIndex((e) => e.kind === LOG_KIND.BOOT_START);
    expect(start, 'the log holds BOOT_START').toBeGreaterThanOrEqual(0);
    const seqs = log.map((e) => e.seq);
    expect(seqs, 'sequence numbers increase').toEqual(seqs.toSorted((a, b) => a - b));
    const first = log.findIndex((e) => e.kind === LOG_KIND.UI_FIRST);
    expect(first, 'UI_FIRST follows BOOT_START').toBeGreaterThan(start);
    const pushed = async (start: 'cold' | 'snapshot') => {
      session.client.drainEvents();
      await reach(session, card, start);
      return session.client
        .drainEvents()
        .map((e) => e.kind)
        .filter((k) => KINDS.includes(k));
    };
    const cold = await pushed('cold');
    expect(cold.at(-1), 'the cold boot ends with firmware.loaded').toBe('firmware.loaded');
    expect(cold.indexOf('session.changed'), 'the session changes before it').toBeLessThan(
      cold.indexOf('firmware.loaded'),
    );
    expect(await pushed('snapshot'), 'a restore pushes the same').toEqual(['session.changed', 'firmware.loaded']);
  }, 900_000);
});
