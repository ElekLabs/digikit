import { hasDsp, word } from '@digi/test-support';
import { expect, test } from 'vitest';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress, portHasAnchor } from '@digi/regression/runtime/device-data.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { liveRelayPool } from '@digi/regression/runtime/memory-cell.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { servicePath } from '@digi/regression/runtime/service-files.ts';
import { playBars } from '@digi/regression/runtime/sequencer-song.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    'the relay site of a device with no SHARC (the peer-audio device): the jmp.l at the real site, the real tail through a played transport, and a reload that reuses the entry; the SHARC devices run the real tail in sequencer-audio',
  devices: { where: 'capabilities.dsp', is: 'peer' },
  modules: ['test/sequencer-skip', 'core/services/sequencer'],
  sources: ['sdk/decl/imports/sequencer.toml', 'sdk/decl/services/sequencer.toml'],
});

/**
 * The `sequencer` service on a device with a relay site and no SHARC DSP (the peer-audio device). The devices with a SHARC run the same checks on the real firmware in `sequencer-audio.device.test.ts` (the `jmp.l` at the real site, the row word, the reload that reuses the entry, and three played phases ending on `expectNoFault`); the installer's claim logic is also a host case over a fake platform (`relay_tests.rs`), which does not count as cover for the firmware path. The devices whose port declares the builder's relay site (`devicesOf(portHasAnchor ...)`; the record leaves `devices` to the `ports` of the service module, which `patchkit port check` holds to the same
 * declaration) (docs/plans/site-relay.md, finding 194). The service loads because a selected module needs it:
 * the fixture `test/sequencer-skip` opens the service and calls `dk_sequencer_skip_tracks` in `init`. The service binds the relay hook `cf.sequencer.hook.isr_build_trig_call`, the call of the audio-track trig
 * builder in the per-tick interrupt handler. Only what the firmware shows is asserted: the relay installs the site (the stock `jsr` of the builder and the `bra.b` after it become a `jmp.l` to a pool entry), the
 * transport plays for bars with no fault (the relayed call runs through the tail the entry built from the port's recipe), the entry's descriptor row (the callback word the stub reads) is non-zero
 * while the service runs, and a reload while stopped succeeds and reuses the entry (the site bytes are the same). The refusal of a reload while the transport plays is
 * the generic rule `E_RELOAD_PLAYING`, proved in `runtime/core/tests/reload.device.test.ts` (c). The claim logic is unit tests (`tests/` of the crate); whether a skipped track is silent is the PCM test `sequencer-audio.device.test.ts`.
 * The row is zeroed when the service stops, which no device path shows (a live job takes a module down and leaves the services up, `providers.device.test.ts`): `pool.vacate` is unit-tested (`relay/pool/tests.rs`) and the host assembly test stops the service. No SHARC. Waits are on emulated time and on the daemon's job state.
 */
const SERVICE = 'sequencer';
const FIXTURE = 'test/sequencer-skip';
const SITE = 'cf.sequencer.site.isr_build_trig_call';
const JMP_L = 0x4ef9; // `jmp.l ABS` opcode word
const DESC_ROW = 32; // the offset of the row word in a pool entry (the descriptor, runtime/core/src/rs/src/package/loader/relay/entry.rs)
const BARS = 2;
const DRAINED = { drained: true } as const;

cardRigs('sequencer: the trig builder relay', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SITE) && !hasDsp(d)), dsp: 'zero', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('the relay site is installed, the transport plays with no fault, its row is set while the service runs, and a reload stopped reuses the entry', async () => {
    const rt = await h.load('sequencer', { modules: [FIXTURE], selection: [moduleStorePath(h.device, FIXTURE)] });
    const loaded = await bootInfo(rt.session, h.plan);
    expect(loaded.results.slice(0, 1), 'the fixture loads, so the sequencer service was loaded for its need').toEqual([0]);
    const site = portAnchorAddress(h.device, FIRMWARE[h.device], SITE);
    const head = async () => [await word(rt.session, site), await word(rt.session, site + 4)];

    const [first, entry] = await head();
    expect(first! >>> 16, 'the site starts with jmp.l').toBe(JMP_L);
    const target = ((first! & 0xffff) << 16 | entry! >>> 16) >>> 0;
    const { base: relayBase, len: relayLen } = await liveRelayPool(rt.session, h.plan);
    expect(relayLen, 'the runtime claimed its relay pool').toBeGreaterThan(0);
    expect(target, 'the jmp.l target is inside the relay pool, not in the builder').toBeGreaterThanOrEqual(relayBase);
    expect(target).toBeLessThan(relayBase + relayLen);
    const row = () => word(rt.session, target + DESC_ROW);
    expect(await row(), 'the entry the site jumps to holds the service callback in its row').not.toBe(0);

    await rt.ui.tap('PLAY', { until: DRAINED });
    await playBars(rt, BARS);
    await rt.session.expectNoFault('trig builder through the relay');

    await rt.ui.tap('STOP', { until: DRAINED });
    await rt.ui.tap('STOP', { until: DRAINED });
    const before = await head();
    expect(await h.usb(rt, (dk) => dk.reloadAndWait(servicePath(SERVICE))), 'stopped: the reload goes through').toEqual({ result: 0, unloaded: true });
    expect(await head(), 'the reload reuses the pool entry: the site is not patched again').toEqual(before);
    expect(await row(), 'the reload filled the row of the same entry again').not.toBe(0);
    await rt.session.expectNoFault('after the reload');

  });
});
