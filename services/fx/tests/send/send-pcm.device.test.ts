import path from 'node:path';
import { expect, test } from 'vitest';
import { encoder, pollUntil } from '@digi/test-support';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { hasSlotBus, slotBusAddress } from '@digi/regression/runtime/device-data.ts';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { dspWords, runFrames, FXR } from '@digi/regression/runtime/dsp-state.ts';
import { FX, SINE, triggerFrame } from '@digi/regression/runtime/fixtures.ts';
import { selectSine } from '@digi/regression/runtime/fx-session.ts';
import { amountShown, pokeHalfword, soundWordAddress } from '@digi/regression/runtime/fx-track-ui.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { awaitSilentOutput, captureNote, pausedTrigger } from '@digi/regression/runtime/note-capture.ts';
import { addedFactorOf, alignedCompare, readPcm } from '@digi/regression/runtime/pcm-files.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { chordCase } from './send-bus-chord.ts';
import { trackRouteSuite } from './track-send-support.ts';

// Track FX send page (setup: track-send-support.ts), PCM, on the card with the send effect and the sine track: knob turns and notes on one
// boot; the chord of a device with voice slots on two more (send-bus-chord.ts). The `dry` capture is not a card without the effect: the effect
// is loaded and runs, with every send amount at zero.
// What the host and the rig prove and is not repeated here: the gain is the amount squared, an amount of zero leaves the return bit for bit, the
// slot sum and free slots on the send route (runtime/platform/fx/tests/fx-send.rig.test.ts, fx-send-slots.rig.test.ts); which effects get a
// send cell, the send limit and the capacity refusal (services/fx/tests/row_wants.rs, bound_table.rs, refusals.rs). The knob words, pages and
// settings are in track-send-knobs.device.test.ts, the second send effect in second-send-effect.device.test.ts.

/** The longest silence inside a tail of this card's effect (`FX`): a gain keeps no samples. */
const LONGEST_GAP_FRAMES = 0;

trackRouteSuite('route-pcm', { machines: [SINE], initial: 'send', presets: ['send'], dsp: 'sharc' /* PCM compares */ }, (t) => {
  const { device, context, chain, amounts, capacity, pageTwo } = t;
  const boot = t.booter('send');
  test('a send knob adds half of its own track to the sound, and another track adds nothing', async () => {
    const { runtime, state } = await boot('send', [SINE, FX], 'send');
    const { session } = runtime;
    const { profile, artifacts, plan } = context;
    expect(state.results).toEqual([0, 0]);
    await capacity(runtime, 1);
    await selectSine(runtime, profile);
    const slotBus = hasSlotBus(device, FIRMWARE[device]) ? slotBusAddress(device, FIRMWARE[device]) : undefined;
    const note = async (tag: string) => {
      await awaitSilentOutput(session, LONGEST_GAP_FRAMES); // the sine's release goes on after the key
      const file = path.join(artifacts, `${tag}.wav`);
      await captureNote(session, { file, trigger: (await pausedTrigger(session)).trigger, tag });
      await rpc(session, 'run.mode', { mode: 'free' });
      return file;
    };
    const noTrack = Array<number>(16).fill(0);
    const amountsRead = async (want: number[]) => {
      await pollUntil(runtime.clock, () => amounts(runtime), (now) => now.join() === want.join(), {
        withinMs: 5000,
        message: `the send amounts ${want.join()} reach the registry row`,
      });
    };

    // every amount is zero: the reference (the rig: zero leaves the return bit for bit)
    await amountsRead(noTrack);
    const dry = await note('dry');

    // The knob to an end of its range, where it stops: one encoder event per read until the page's Sound word shows the end (the firmware takes
    // several events before the amount moves, so no single one can be waited for).
    const turnTo = async (track: number, end: 0 | 127) => {
      await pollUntil(
        runtime.clock,
        async () => {
          const shown = await amountShown(session, profile, track);
          if (shown !== end) await session.client.inputTurn(encoder('ENC A'), end === 0 ? -8 : 8);
          return shown;
        },
        (shown) => shown === end,
        { withinMs: 30_000, intervalMs: 40, message: `the send amount on the knob reaches ${end}` },
      );
    };

    // a knob turn to the full amount of track 1 is heard at half the input
    await pageTwo(runtime); // the send knob is on page 2 of the FX key
    await turnTo(0, 127);
    await amountsRead([127, ...noTrack.slice(1)]);
    const full = await note('full');
    const factor = addedFactorOf(dry, full);
    record(artifacts, 'send-added-factor', { added_factor: factor });
    expect(Math.abs(factor / 0.5 - 1), 'a full send adds half the input').toBeLessThan(0.001);

    const row = (await chain(runtime))[0]!;
    expect(row[FXR.ROUTE], 'the effect is routed to the send bus').toBe(1);
    expect(row[FXR.WAS], 'send effect ran').toBe(1);
    expect(row[FXR.DIS], 'send effect remains active').toBe(0);
    expect(row[FXR.NFAULT], 'send effect has no fault').toBe(0);
    const calls = async () => (await dspWords(session, row[2]!, 1))[0]!;
    // paused: the only frames between the two reads are the 100 run here
    await rpc(session, 'run.mode', { mode: 'paused' });
    const before = await calls();
    await runFrames(session, 100);
    const ran = (await calls()) - before;
    await rpc(session, 'run.mode', { mode: 'free' });
    expect(ran, 'send runs once per block, without a second master-chain call').toBeGreaterThanOrEqual(90);
    expect(ran).toBeLessThanOrEqual(110);

    // the same amount on track 2 instead: track 1's note does not reach the send bus
    // Track 2 gets its amount in its Sound word, not from the knob: a track is selected with TRK held, the firmware hands a turn to the UI some
    // ticks after it takes it, and a turn that arrives while TRK is down changes every track (stock Control All). turnTo can leave one such
    // turn on the way, and an amount at its end shows nothing that says it arrived. The knob on track 2 is in track-send-knobs.device.test.ts.
    await turnTo(0, 0);
    await pokeHalfword(session, await soundWordAddress(session, profile, 1, profile.fx.send_indices[0]!), 127 << 8);
    await amountsRead([0, 127, ...noTrack.slice(2)]);
    // sample for sample from the onsets on; where the onset falls moves by whole DSP blocks from note to note (stock-parity.device.test.ts
    // holds the timing against the untouched firmware), so only its parity is checked: an odd shift swaps left and right
    const other = alignedCompare(readPcm(dry), readPcm(await note('other')));
    expect(other.differ, "track 1's note is the dry one").toBe(0);
    expect(Math.abs(other.shift! % 2)).toBe(0);

    await context.evidence(runtime, 'send-pcm', true);

    // on the device that sums the send over voice slots: a chord, and free slots
    if (slotBus !== undefined) {
      let chordRuntime = runtime;
      await chordCase({
        boot: async (tag) => {
          chordRuntime = (await boot(tag, [SINE, FX], 'send')).runtime;
          await selectSine(chordRuntime, profile);
          return chordRuntime.session;
        },
        row: async () => (await chain(chordRuntime))[0]!,
        rows: planSymbol(plan, 'fx.rows'),
        slotBus,
        trigger: triggerFrame(device),
        artifacts,
      });
    }
  });
});
