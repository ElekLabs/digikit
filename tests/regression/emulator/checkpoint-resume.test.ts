import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { expect, test } from 'vitest';
import { pollUntil, waitClock, word, type Session } from '@digi/test-support';
import { bootInfo, MB_ARG, pokeWord, setSelection } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { cardOverlay, linkCard } from '@digi/regression/runtime/write-safety.ts';

/**
 * Resume snapshot spike: the daemon's `checkpoint` saves the running coupled pair at a quiet point under the key that the next
 * `firmware.load` of the same card computes, so the load restores it (about a second) instead of cold booting (40 to 50 s).
 *
 * Firmware only: what the firmware keeps. The guest's card write (the module selection through the mailbox) and a word of its RAM
 * must come back from the restored pair, and the restored pair must run (emulated time and DSP frames advance). Whether a
 * saved state restores exactly is the emulator's: no host-side check can see it.
 */
const SENTINEL = 0x5a17c0de;
const SESSION_MARKER = '.workbench-session';
const sha = (file: string) => createHash('sha256').update(fs.readFileSync(file)).digest('hex');
const RELOADS = 3;

type Status = { dsp_frames: number; cf: { icount: number } };
type Digests = { cf: string; dsp: string; dsp_state: string; dsp_clock: number; dsp_instructions: number };
type Immediate = { icount: number; frames: number; digests: Digests };

/** Step the paused daemon in the controller's own chunks until a save is accepted (no DSPI1 interrupt or MIDI byte in flight); the digests there. */
async function advance(session: Session): Promise<Pick<Immediate, 'icount'> & { tries: number; digests: Digests }> {
  // one emulated second first (130 M ColdFire instructions), so the continuation is compared far from the restore point
  await rpc(session, 'step', { instructions: 130_000_000 });
  for (let tries = 1; tries <= 40; tries++) {
    await rpc(session, 'step', { instructions: 250_000 });
    const saved = await rpc<Immediate>(session, 'checkpoint', { immediate: true }).catch(() => undefined);
    if (saved) return { tries, icount: saved.icount, digests: saved.digests };
  }
  throw new Error('no save point in 40 chunks');
}

cardRigs('checkpoint resume', { dsp: 'sharc', roots: RT, symbols: [...CARD_SYMBOLS], hold: true }, (h) => {
  test('a checkpoint resumes the running pair on the same card, and a card change misses', async () => {
    const mod = h.mod('test/sine', 'm0');
    const base = await h.card({ modules: [mod], selection: [], stableBlocks: 300 });
    // a card of its own: the checkpoint writes overlay.bin and resume.key next to the image
    const dir = path.join(h.runtime.session.runDir, 'resume-card');
    const card = linkCard(base, dir, cardOverlay(base));
    const rt = await h.boot(card);
    const { session } = rt;
    await h.ready();
    await pollUntil(
      rt.clock,
      () => bootInfo(session, h.plan),
      (info) => info.stable === 1,
      { withinMs: 10_000, message: 'the boot ends its stable period' },
    );

    // state the firmware keeps: a card write (the selection record) and a RAM word
    expect(await setSelection(session, h.plan, [mod.name]), 'the selection answers 0').toBe(0);
    const scratch = planSymbol(h.plan, 'DKRT_MAILBOX') + MB_ARG;
    await pokeWord(session, scratch, SENTINEL);
    const records = await h.records();
    expect(records[0]?.paths, 'both record copies hold the selection').toEqual([mod.name]);

    const started = Date.now();
    const saved = await rpc<Record<string, number | string | boolean> & { digests: Digests }>(session, 'checkpoint', {
      within_s: 20,
    });
    const checkpointMs = Date.now() - started;
    // `published` is false when an earlier run saved the same state: the token is a digest of it, so the key is the same
    expect(typeof saved.key, JSON.stringify(saved)).toBe('string');
    // the overlay the checkpoint wrote beside the card is the one `card.overlay` dumps (a workspace saves the file, and an autosave dumps
    // the runtime: the two must be one card, or the autosave would move a checkpointed card off its saved state)
    const dump = path.join(session.runDir, 'overlay-after-checkpoint.bin');
    await rpc(session, 'card.overlay', { path: dump, card });
    expect(sha(dump), 'the runtime dumps the overlay the checkpoint saved').toBe(sha(path.join(dir, 'overlay.bin')));
    // the original runs on from the checkpoint: the digests at the first save point after it are the reference of the continuation
    const after = await rpc<Status>(session, 'status');
    const original = await advance(session);
    expect(
      (await rpc<Status>(session, 'status')).dsp_frames,
      'the emulator runs on after the checkpoint',
    ).toBeGreaterThan(after.dsp_frames);

    const reloadMs: number[] = [];
    for (let i = 0; i < RELOADS; i++) {
      const next = await h.boot(card);
      const load = next.session.loadResult;
      expect(load.cache_hit, `reload ${i}: a snapshot hit ${JSON.stringify(load.runtime)}`).toBe(true);
      expect(load.start_used).toBe('snapshot-cache');
      reloadMs.push(next.session.lastReload?.loadMs ?? NaN);
      expect(await word(next.session, scratch), 'the RAM word of the checkpoint is back').toBe(SENTINEL);
      expect(await h.records(), 'the card reads back the same data').toEqual(records);
      const before = await rpc<Status>(next.session, 'status');
      await waitClock(next.clock, 200);
      const later = await rpc<Status>(next.session, 'status');
      expect(later.cf.icount, 'emulated time advances').toBeGreaterThan(before.cf.icount);
      expect(later.dsp_frames, 'audio frames are produced').toBeGreaterThan(before.dsp_frames);
    }
    const sorted = [...reloadMs].sort((a, b) => a - b);
    console.info(
      `${h.device} checkpoint: ${checkpointMs} ms wall (save ${(Number(saved.save_seconds) * 1000).toFixed(0)} ms, waited ${saved.waited_instructions} instructions), ` +
        `cf ${saved.cf_bytes} B, dsp ${saved.dsp_bytes} B, ${saved.overlay_sectors} overlay sectors; ` +
        `reload ms ${reloadMs.map((m) => m.toFixed(0)).join('/')} (min ${sorted[0]!.toFixed(0)}, median ${sorted[1]!.toFixed(0)})`,
    );

    // round trip: restore the checkpoint (paused, no NO press) and save again before anything runs
    const { session: current } = h.runtime;
    const prepared = current.preparedRuntimeImage;
    expect(prepared, 'a prepared runtime image').toBeDefined();
    const restore = (start: 'auto' | 'snapshot') =>
      current.client.firmwareLoad({
        syx: prepared!.syx,
        card,
        base_sha256: prepared!.baseSha256,
        replace: false,
        force: true,
        start,
        auto_no: false,
      });
    await rpc(current, 'run.mode', { mode: 'paused' });
    expect((await restore('auto')).cache_hit, 'the round-trip load hits').toBe(true);
    const restored = await rpc<Immediate>(current, 'checkpoint', { immediate: true });
    console.info(
      `${h.device} round trip: checkpoint ${JSON.stringify(saved.digests)} restored ${JSON.stringify(restored.digests)}`,
    );
    expect(restored.digests, 'a save right after the restore equals the checkpoint, byte for byte').toEqual(
      saved.digests,
    );
    const resumed = await advance(current);
    console.info(`${h.device} continue: original ${JSON.stringify(original)} restored ${JSON.stringify(resumed)}`);
    expect(resumed, 'the restored run continues as the original did').toEqual(original);

    // any further card change misses: `start: snapshot` never boots cold, so it fails at once on a miss
    const missing = () =>
      restore('snapshot').then(
        () => 'hit',
        (e: Error) => e.message,
      );
    const put = (file: string, bytes: string | Buffer) => {
      fs.rmSync(file, { force: true }); // card.key is read-only
      fs.writeFileSync(file, bytes);
    };
    const keyFile = path.join(dir, 'card.key');
    const key = fs.readFileSync(keyFile, 'utf8');
    put(keyFile, `${key.trim()}-changed`);
    expect(await missing(), 'another card id misses').toMatch(/no cached pair/);
    put(keyFile, key);
    const resumeFile = path.join(dir, 'resume.key');
    const token = fs.readFileSync(resumeFile, 'utf8');
    fs.rmSync(resumeFile);
    expect(await missing(), 'without the resume token the card is the pair of another state').toMatch(/no cached pair/);
    put(resumeFile, token);
    const overlayFile = path.join(dir, 'overlay.bin');
    const overlay = fs.readFileSync(overlayFile);
    put(overlayFile, Buffer.concat([overlay, Buffer.alloc(1)]));
    expect(await missing(), 'a changed overlay misses').toMatch(/no cached pair|overlay|unusable/);
    put(overlayFile, overlay);
    expect(await missing(), 'the card put back hits again').toBe('hit');
  }, 900_000);
});

/**
 * What a Workbench workspace does with a checkpoint (`apps/desktop/src-tauri/src/workspace/bundle.rs`): it mounts a card in a folder of its own
 * with a content key and the session marker, saves the card the checkpoint left (overlay, token), and mounts that again in another folder.
 * The unit tests there prove the identity the controller computes for both mounts is equal; this proves the daemon's key is.
 */
cardRigs(
  'checkpoint resume of a workspace card',
  { dsp: 'sharc', roots: RT, symbols: [...CARD_SYMBOLS], hold: true, devices: ['dn2'] },
  (h) => {
    test('a card with a content key and the session marker resumes after a remount in another folder', async () => {
      const mod = h.mod('test/sine', 'm0');
      const base = await h.card({ modules: [mod], selection: [], stableBlocks: 300 });
      // the workspace names its base image by hash; the card cache's own id of the base stands for it here
      const key = `workbench:fixture:${fs.readFileSync(path.join(path.dirname(base), 'card.key'), 'utf8').trim()}`;
      const mount = (name: string, marker: 'fresh' | 'used', saved?: { overlay: Buffer; token: string }) => {
        const dir = path.join(h.runtime.session.runDir, name);
        const card = linkCard(base, dir, saved?.overlay ?? cardOverlay(base));
        for (const [file, text] of [
          ['card.key', key],
          [SESSION_MARKER, marker],
          ...(saved ? [['resume.key', saved.token]] : []),
        ] as const) {
          fs.rmSync(path.join(dir, file), { force: true });
          fs.writeFileSync(path.join(dir, file), text);
        }
        return { dir, card };
      };

      const first = mount('workspace-a', 'fresh');
      const rt = await h.boot(first.card);
      await h.ready();
      await pollUntil(
        rt.clock,
        () => bootInfo(rt.session, h.plan),
        (info) => info.stable === 1,
        { withinMs: 10_000, message: 'the boot ends its stable period' },
      );
      const scratch = planSymbol(h.plan, 'DKRT_MAILBOX') + MB_ARG;
      await pokeWord(rt.session, scratch, SENTINEL);
      const saved = await rpc<{ resume: string }>(rt.session, 'checkpoint', { within_s: 20, card: first.card });
      expect(fs.readFileSync(path.join(first.dir, SESSION_MARKER), 'utf8'), 'the checkpoint marks the card used').toBe(
        'used',
      );

      // the workspace's save and its next mount, in another folder and at another time
      const second = mount('workspace-b', 'used', {
        overlay: fs.readFileSync(path.join(first.dir, 'overlay.bin')),
        token: saved.resume,
      });
      const next = await h.boot(second.card);
      expect(next.session.loadResult.cache_hit, 'the remount restores the checkpoint').toBe(true);
      expect(next.session.loadResult.start_used).toBe('snapshot-cache');
      expect(await word(next.session, scratch), 'the RAM word of the checkpoint is back').toBe(SENTINEL);
      // what the Log line is made of: the load says the card named a checkpoint and restored it
      const info = await rpc<{ firmware: { runtime: { resume: { hit: boolean; token: string } } } }>(
        next.session,
        'status',
      );
      expect(info.firmware.runtime.resume).toMatchObject({ hit: true, token: saved.resume });
    }, 900_000);
  },
);
