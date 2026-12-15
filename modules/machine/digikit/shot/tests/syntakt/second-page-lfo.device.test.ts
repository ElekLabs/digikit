import { stableFrameHash } from '@digi/regression/runtime/panel-waits.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { expect, test } from 'vitest';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { POSITION, SHOT_TRACK, secondPageRig, tap } from './second-page-rig.ts';

// An LFO whose destination is a wave page parameter of a SHOT track moves that parameter and not the first page's one of the same knob. The wave page's codes are the codes of
// SHOT's own parameter rows (the page binds START and END, which the first page holds too), so the LFO's destination list and the CC mapping, both keyed by code, need no change
// (finding 200; statically the rows are in the table: `ck_native` refuses a binding to a parameter the machine does not own). Only the firmware shows that the LFO reaches the
// word. Written, not run: the destination is chosen by the LFO's DEST control (CC 105 of LFO 1, the array index of the destination word, and DEPTH CC 109; services/lfo/tests/shapes/lfo-rig.ts).

// the index of a knob position's word in the Sound array (the formula of `storedKnobWord`)
const frame = deviceProfile('st').modules!.frame!;
const soundIndex = (position: number) =>
  frame.mirror_base + position + (frame.group ? (frame.gap ?? 0) * Math.floor(position / frame.group) : 0);

describeOn('st', 'SHOT wave page parameter as an LFO destination on the Syntakt', () => {
  const { withShot } = secondPageRig('SHOT second page LFO');

  // [O] skipped: the guessed gesture is wrong on the Syntakt. CC 105 / 109 are the LFO 1 numbers of the Digitakt II and Digitone II (services/lfo/tests/shapes/lfo-rig.ts);
  // with them START of the SHOT track took one value for 8 s of emulated time, so the Syntakt's LFO is not reached that way (its LFO numbers, destination list and the word an
  // LFO writes are not in devices/syntakt.toml). Needs the Syntakt's own LFO destination path (ModDestListView, finding 177) before it can run.
  test.skip('an LFO on START moves START and leaves PLAY', async () => {
    await withShot([SHOT_TRACK], async ({ rt, word }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      await stableFrameHash(rt); // TRIG shows the SRC page, whose first page is the SYN page; the SYN key would page on a SHOT track
      const start0 = await word(SHOT_TRACK, POSITION.start);
      const play0 = await word(SHOT_TRACK, POSITION.play);
      // LFO 1 of the selected track: DEST = the index of START's word in the Sound array, DEPTH full
      await sendCc(rt, 1, 105, soundIndex(POSITION.start));
      await sendCc(rt, 1, 109, 127);
      const seen = new Set<number>();
      await pollEmulated(
        rt.session,
        async () => {
          seen.add(await word(SHOT_TRACK, POSITION.start));
          return seen.size;
        },
        (n) => n > 3,
        { emulatedMs: 8000, message: 'START takes several values while the LFO runs' },
      );
      expect(await word(SHOT_TRACK, POSITION.play), 'PLAY is not the destination').toBe(play0);
      expect(seen.has(start0) || seen.size > 1).toBe(true);
    });
  });
});
