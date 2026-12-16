// SPIKE (throwaway): do the low bytes of START and END survive? The module's SMP click (hacked) writes START=0x1234, END=0x5678 through dk_machine_param_set.
import fs from 'node:fs';
import { stableFrameHash } from '@digi/regression/runtime/panel-waits.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { emulatorClock, waitClock } from '@digi/test-support';
import { test } from 'vitest';
import { ENCODER } from './overlay-screen.ts';
import { POSITION, SHOT_TRACK, secondPageRig, tap } from './second-page-rig.ts';

const OUT = process.env.SPIKE_OUT ?? '/tmp/spike-playhead';
describeOn('st', 'spike words', () => {
  const { withShot } = secondPageRig('spike words');
  test('START 0x1234 and END 0x5678', async () => {
    fs.mkdirSync(OUT, { recursive: true });
    await withShot([SHOT_TRACK], async ({ rt }) => {
      const { session, ui } = rt;
      const device = 'st' as const;
      const pa = deviceProfile(device).adapter!.peer_audio!;
      const hx = (n: number) => '0x' + n.toString(16);
      const stored = async () => ({ start: hx(await storedKnobWord(rt, device, SHOT_TRACK, POSITION.start)), end: hx(await storedKnobWord(rt, device, SHOT_TRACK, POSITION.end)) });
      const peek = async (addr: number, len: number) => Buffer.from(((await session.client.call('mem.peer.peek', { addr, len })) as { hex: string }).hex, 'hex');
      const peerWords = async () => {
        const b = await peek(0x80008000, 0x14 * 8);
        return [...Array(10).keys()].map((k) => hx(b.readUInt16BE(0x14 * (SHOT_TRACK - 1) + 2 * k)));
      };
      const log: Record<string, unknown> = { positions: POSITION, peer_state_base: pa.state_base };
      log.before = await stored();
      await ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      await stableFrameHash(rt);
      await ui.tap(`PUSH ${'ABCDEFGH'[ENCODER.smp]}`, tap); // the hacked click: sets START and END
      await waitClock(emulatorClock(session), 600);
      log.afterSet = await stored();
      const trig = async () => { await session.client.inputTap(session.key(`TRIG ${SHOT_TRACK}`), 200 * 132_000); await waitClock(emulatorClock(session), 300); };
      log.peerBeforeTrig = await peerWords();
      await trig();
      log.peerAfterTrig = await peerWords();
      log.afterTrig = await stored();
      fs.writeFileSync(`${OUT}/words-st.json`, JSON.stringify(log, null, 1));
    });
  }, 600_000);
});
