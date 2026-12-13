import fs from 'node:fs';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/runtime/rig/runtime-rig.ts';
import { seedSettingsCard } from '@digi/regression/runtime/project-kit.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { afterAll, expect, test } from 'vitest';
import { toneWav, storeSampleCard } from './store-sample-card.ts';

// The Syntakt's stock firmware restarts the peer CPU: it tests the shared window with a pattern, uploads the peer image again, and the peer's program writes its mailbox
// version again (Em's hardware, finding 172). The emulator's `peer.restart` hook does the same in the middle of a pool load: only the firmware's peer shows what MAIN's
// platform does with a peer that forgets its pool and answers late. Window facts: the RAM is 4 KB repeated (finding 172), the stock fill 0xBEEF stands in the mailbox
// words until the program's own version appears.

const shot = 'digikit/shot';
const debug = 'digikit/debug';
const samplePath = 'restart-fixture';
const FRAMES = 960_000; // 20 s: the load takes seconds of emulated time, so the restart lands inside it
const PATTERN = 0x55aa55aa;
const FILL = 0xbeefbeef;
const V8 = 0x44504108;
const MAIN_WINDOW = 0x1000_0000;
const MAILBOX = MAIN_WINDOW + 0x600;
// A word that no stock transfer and no digikit write touches while the test looks (MAIN's frame copy rewrites 0..0x1af every audio frame): the last word of the free gap.
const QUIET = 0x5fc;
const tap = { holdMs: 40, until: { drained: true } } as const;

describeOn('st', 'the Syntakt peer restarts in the middle of a pool load', () => {
  const device = 'st' as const;
  let dir: string | undefined;
  afterAll(() => {
    if (dir) fs.rmSync(dir, { recursive: true, force: true });
    handle.runtime.session.keepDiagnostics();
  });
  const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
  const shotPack = pack(shot);
  const debugPack = pack(debug);
  const handle = runtimeRig(device, 'peer restart', {
    lifecycle: 'fresh',
    image: { kind: 'daemon' },
    fresh: true,
    dsp: 'cold',
    safety: { policy: 'off' },
    cards: { async cardImage() {
      const made = await storeSampleCard(device, { prefix: 'peer-restart', name: samplePath, shotPack, debugPack, wav: toneWav(FRAMES) });
      dir = made.dir;
      seedSettingsCard(made.card, device, [[`${shot}/pool.0`, Buffer.from(samplePath).toString('hex')]]);
      return made.card;
    } },
  }).fresh();

  test('a stock upload leaves the pattern and the stock fill in the window, which repeats every 4 KB', async () => {
    const rt = handle.runtime;
    const { session, ui } = rt;
    const { client } = session;
    await expectRuntimeBoot(rt);
    const peek = async (addr: number) => ((await client.call('mem.cf.peek', { addr })) as { value: number }).value >>> 0;
    // The peer audio path starts with the first transport run, and the pool load begins with it.
    await ui.tap('TRIG 1', tap);
    await ui.tap('PLAY', tap);
    await ui.tap('STOP', tap);
    await pollEmulated(session, async () => (await peek(MAILBOX)) === V8, Boolean, { emulatedMs: 10_000, message: 'the peer program wrote its version' });

    await client.call('peer.restart', { pattern: PATTERN, delay_ms: 500 });
    // MAIN sees what a stock upload leaves: the RAM-test pattern (the window is 4 KB repeated, so its mirror at 0x1000 shows it too; read at a word that MAIN's frame copy leaves alone) and the stock fill, no version.
    expect(await peek(MAIN_WINDOW + QUIET), 'the pattern is in the window').toBe(PATTERN);
    expect(await peek(MAIN_WINDOW + 0x1000 + QUIET), 'the window repeats every 4 KB').toBe(PATTERN);
    expect(await peek(MAILBOX), 'the stock fill stands where the version was').toBe(FILL);
  });

  // Known gap (finding 136, "Known emulator-vs-hardware gap"): on hardware stock MAIN re-streams the peer image after a restart (window AAAA/5555 state 4, upload state 0xA, then our
  // V8). The emulator does not run that re-stream: the restarted stock entry waits at boot step 4 for MAIN's handshake, so the version never returns. Flip to a plain `test` when
  // the stock MAIN trigger is found and the stock code runs it.
  test.fails('the peer writes its version again and the pool load in flight still publishes in full', async () => {
    const rt = handle.runtime;
    const { session } = rt;
    const { client } = session;
    const events = await rt.listen();
    const peek = async (addr: number) => ((await client.call('mem.cf.peek', { addr })) as { value: number }).value >>> 0;
    // the peer's boot record (window 0x5b0: magic, generation, enable, step, details) tells how far its program got
    const record = async () => (await Promise.all([...Array(10).keys()].map((i) => peek(MAIN_WINDOW + 0x5b0 + 4 * i)))).map((w) => w.toString(16)).join(' ');
    await pollEmulated(session, async () => ({ word: await peek(MAILBOX), record: await record() }), (v) => v.word === V8, { emulatedMs: 10_000, message: 'the peer program writes its version again' });

    // The pool load that was in flight still publishes the whole sample into the new peer.
    const load = await events.until('POOL_LOAD', (e) => (e.args[1]! | 0) === 0, { withinMs: 60_000 });
    expect(load.args[2], 'the sample was published in full').toBe(FRAMES);
    await session.expectNoFault('a peer restart in the middle of a pool load');
  });
});
