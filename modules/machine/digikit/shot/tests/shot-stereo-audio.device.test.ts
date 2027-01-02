import path from 'node:path';
import { peakBetween } from '@digi/signal';
import { expect } from 'vitest';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { grid, placeOf } from '@digi/regression/runtime/glyph-screen.ts';
import { storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { setTrackMachine } from '@digi/regression/runtime/panel-waits.ts';
import { playOffered } from './play-offered.ts';
import { AUDIBLE, RATE, allFinite, captureNote, expectSplitPair, onset, tone, until, type Capture } from './shot-support.ts';
import { START_FRAMES, START_LEFT, START_RIGHT, startChannel } from './shot-start.ts';
import { dn2Tests, type Dn2 } from './shot-dn2-support.ts';

// DN2 OS 1.12, the dsp-voice stereo hooks (docs/design/dn2-stereo.md) with SHOT playing pool samples: L/R tones through the stock filter and pan,
// retrigger, every FLTR page 1 knob position, and the pan encoder. Pool, DDR and supersede checks are in shot-pool-planes and shot-supersede
// (setup: shot-dn2-support.ts). Each phase selects the file it plays into entry 0 (`api.select(file, 0)` is clear + add), so no phase depends on another.
// Last: the pan phase leaves the track pan turned hard right, so no later phase may depend on the pan.

dn2Tests('DN2 stereo audio: first note, retrigger, filter types, pan', 'shot-stereo-audio', ['a', 'k', 'u', 'r', 't', 's'], async (c: Dn2) => {
  const { runtime, session, api, settle, mem, ui, turns, log, phase, sym, dspWords, link, file, artifacts, expectNoNewFault } = c;

  /** The stereo hooks' own counters (core/dsp-voice, dn2-stereo.md): stereo slots stamped in the last block, stamped slots a stage without a twin cleared, the
   * stamps of the 16 slots against the heartbeat, and the peak of each slot's R buffer. */
  const stereoDiag = async () => {
    const rb = await mem.dsp(sym('_gs_rbuf'), 16 * 128);
    const floats = Buffer.from(rb.hex, 'hex');
    const rPeaks = Array.from({ length: 16 }, (_, v) => {
      let m = 0;
      for (let i = 0; i < 32; i++) m = Math.max(m, Math.abs(floats.readFloatLE(v * 128 + i * 4)));
      return Number(m.toFixed(4));
    });
    const [ns] = await dspWords('_gs_ns', 1);
    const [nbad] = await dspWords('_gs_nbad', 1);
    const [nhb] = await dspWords('_gs_nhb', 1);
    const [heartbeat] = await dspWords('_dv_diag', 1);
    const stamps = await dspWords('_gs_stamp', 16);
    const seen = await dspWords('_gs_seen', 16);
    const cnt = await dspWords('_gs_cnt', 32);
    const [health] = await dspWords('_gs_health', 1);
    return { ns, nbad, nhb, heartbeat, stamps: stamps.map((x) => heartbeat! - x), seen: seen.map((x) => heartbeat! - x), cnt, health, rPeaks };
  };
  /** Put `name` into entry 0 and wait for it. */
  const load = async (name: string) => {
    expect(await api.select(file(name), 0), `select ${name}`).toBe(0);
    expect((await settle(0)).state, `${name} is ready`).toBe(3);
  };

  // ---- 3. stereo audio: SHOT playing L 440 Hz / R 660 Hz through the stock filter and pan -----------------------------------
  await phase('stereo-audio', async () => {
    await load('a');
    const diag: unknown[] = [];
    const cap = await captureNote(runtime, path.join(artifacts, 'note-a.wav'), async (clock) => {
      await until(clock, (await clock()) + 0.8 * RATE);
      diag.push(await stereoDiag());
      await until(clock, (await clock()) + 0.2 * RATE);
      diag.push(await stereoDiag());
      await until(clock, (await clock()) + 0.5 * RATE);
    });
    log.stereoDiag = diag;
    const o = onset(cap);
    log.noteA = { onset: o, frames: cap.l.length, finite: allFinite(cap.l) && allFinite(cap.r) };
    expect(o, 'the note is audible').toBeGreaterThanOrEqual(0);
    expect(allFinite(cap.l) && allFinite(cap.r), 'finite output').toBe(true);
    log.noteASplit = expectSplitPair('A', cap, o + 4800, o + RATE, 440, 660);
    // Every stage between the machine and the pan has an R twin (dn2-stereo.md): the guards never refuse on the default track. `_gs_cnt` words 0 to 12 count the
    // refusals of an unsupported context by stage, 16 a bad R, 17 the cap; bit 0 of `_gs_health` is "some stereo slot played R = L in the last block".
    const last = diag[diag.length - 1] as Awaited<ReturnType<typeof stereoDiag>>;
    expect(last.nbad, 'no stamp cleared by a guard').toBe(0);
    expect(last.cnt.slice(0, 18), 'no refusal, no bad R, no cap').toEqual(Array.from({ length: 18 }, () => 0));
    expect(last.health! & 1, 'health: no stereo slot played R = L').toBe(0);
    await expectNoNewFault('first note');
  });

  // ---- 3b. the start: a sample plays from its first frame on both outputs, on the first note and on a repeat ------------------------------
  await phase('start', async () => {
    const out: Record<string, unknown> = {};
    for (const [name, wants] of [['k', [START_LEFT, START_RIGHT]], ['u', [START_LEFT]]] as const) {
      await load(name);
      for (const note of ['first', 'repeat']) {
        const cap = await captureNote(runtime, path.join(artifacts, `start-${name}-${note}.wav`), async (clock) => {
          await until(clock, (await clock()) + 0.2 * RATE + START_FRAMES + 0.4 * RATE);
        });
        const from = cap.pressedAt ?? 0;
        const ch = [cap.l, cap.r].map((x, side) => startChannel(x, wants[Math.min(side, wants.length - 1)]!.slice(), from));
        out[`${name}.${note}`] = { l: ch[0], r: ch[1], originLminusR: ch[0]!.origin - ch[1]!.origin, pressedAt: from };
        // The first click is narrower because the stock amp fades every note in: the stock sound of track 2 (a sine) rises with a slope of 0.0004 per frame at its start where an
        // unshaped sine of its level would rise at 0.001, and ours is identical on both notes and both channel counts.
        // Measured on DN2 1.12: a fade-in of about 85 frames, so the click at file frame 0 starts 46 to 48 frames in and the
        // click at 100 ten frames late; no block is lost, L and R start together, and from frame 200 the clicks are whole. A lost first block would move the start by 32 or more
        // frames on one output only, or leave a hole in the level (frames 28 to 35 below frames 0 to 3).
        const text = JSON.stringify(out[`${name}.${note}`]);
        for (const [side, x] of ch.entries()) {
          expect(x.starts[0]!, `${name} ${note} ch${side}: the click at frame 0 is heard within the fade-in ${text}`).toBeLessThan(64);
          expect(x.starts.slice(2).map((v, i) => v - wants[Math.min(side, wants.length - 1)]![i + 2]!), `${name} ${note} ch${side}: later clicks in place ${text}`).toEqual(x.starts.slice(2).map(() => 0));
          expect(Math.min(...x.widths.slice(2)), `${name} ${note} ch${side}: later clicks whole ${text}`).toBeGreaterThanOrEqual(63);
          expect(x.level.slice(7, 9).reduce((p, v) => p + v, 0), `${name} ${note} ch${side}: no hole in the first block ${text}`).toBeGreaterThan(x.level[0]! * 2);
          expect(x.tail, `${name} ${note} ch${side}: silent after the end ${text}`).toBeLessThan(0.001);
        }
        expect(Math.abs(ch[0]!.starts[0]! - ch[1]!.starts[0]!), `${name} ${note}: L and R start together ${text}`).toBeLessThanOrEqual(4);
      }
    }
    log.start = out;
  });

  // ---- 4. retrigger: the fade-in of R restarts --------------------------------------------------------------------------------
  await phase('retrigger', async () => {
    expect(await api.select(file('r'), 0)).toBe(0);
    expect((await settle(0)).state).toBe(3);
    const marks: Record<string, number> = {};
    const cap = await captureNote(runtime, path.join(artifacts, 'retrigger.wav'), async (clock) => {
      marks.press = await clock();
      await until(clock, marks.press + 2.3 * RATE);
      await session.client.inputButton(session.key('TRIG 1'), false);
      await session.client.inputButton(session.key('TRIG 1'), true);
      marks.retrig = await clock();
      await until(clock, marks.retrig + 1.3 * RATE);
    });
    // The sample plays tones A (440/660) for 1.2 s, then B (880/1320); the sound starts at the key (run 3: A from the press). At the retrigger it is in B (A
    // is only a leak of the stock stages, about half of B); after it A is back at full level within 0.1 s and B has dropped.
    const level = (hz: number[], from: number, to: number) => hz.reduce((m, f) => m + tone(cap.l, f, from, to) + tone(cap.r, f, from, to), 0);
    const [b0, b1] = [marks.retrig! - 0.45 * RATE, marks.retrig! - 0.1 * RATE];
    const [a0, a1] = [marks.retrig! + 0.6 * RATE, marks.retrig! + 1.2 * RATE];
    const m = {
      marks,
      beforeA: level([440, 660], b0, b1),
      beforeB: level([880, 1320], b0, b1),
      afterA: level([440, 660], a0, a1),
      afterB: level([880, 1320], a0, a1),
      finite: allFinite(cap.l) && allFinite(cap.r),
    };
    log.retrigger = m;
    const text = JSON.stringify(m);
    expect(m.finite, 'finite output').toBe(true);
    expect(m.beforeB, `before the retrigger the sample is in its B part ${text}`).toBeGreaterThan(Math.max(2 * AUDIBLE, m.beforeA * 1.5));
    expect(m.afterA, `after the retrigger the sample starts again with A ${text}`).toBeGreaterThan(Math.max(2 * AUDIBLE, m.beforeA * 2.5));
    expect(m.afterB, `B has dropped after the retrigger ${text}`).toBeLessThan(m.beforeB * 0.6);
    await expectNoNewFault('retrigger');
  });
  log.nonTwinnedStage =
    'not arranged: a filter type that dispatches to the non-twinned cases needs a DN2 filter-type edit on the panel; the model test of dn2-stereo.md covers it';

  // ---- 9. every filter type plays stereo: scan the FLTR page 1 knobs while T plays and read the rate of `_gs_nbad` (stamps a guard of a twin clears). All
  // stages have an R twin, so the rate stays 0 at every position (run 2, before the twins of the shaper and the held sample, showed R = L with `_gs_nbad` rising
  // by one per block on the default track).
  await phase('stereo-config', async () => {
    await load('t');
    const nbad = async () => (await dspWords('_gs_nbad', 1))[0]!;
    const scan: Record<string, unknown>[] = [];
    const marks: Record<string, number> = {};
    await ui.tap('FLTR');
    const cap = await captureNote(runtime, path.join(artifacts, 'stereo-config.wav'), async (clock) => {
      // The track's stock Delay return (default TIME 64: first echo about 1.09 s after the key press, both tones in both channels, then a tail that
      // outlives the voice) adds about -18 dB of the other tone to each channel from then on (run 4: the split window sat at 1.0 to 1.2 s). The audio
      // check is therefore the first row, measured before the echo (key press + 0.45 to 0.75 s); the rows after it only read the guard counter.
      await until(clock, (await clock()) + 0.15 * RATE);
      const rate = async (frames: number) => {
        const [n0, f0] = [await nbad(), await clock()];
        await until(clock, f0 + frames);
        const [n1, f1] = [await nbad(), await clock()];
        return { rate: (n1 - n0) / Math.max(1, f1 - f0) * 32, from: f0, to: f1 };
      };
      scan.push({ enc: 'default', ...(await rate(0.15 * RATE)) });
      for (const enc of ['ENC A', 'ENC B', 'ENC C', 'ENC D', 'ENC E', 'ENC F', 'ENC G', 'ENC H']) {
        for (const dir of [-1, 1]) {
          await turns.burst(enc, 12, dir * 4);
          await ui.settle(50);
          const r = await rate((scan.length === 1 ? 0.3 : 0.15) * RATE); // the first row is the audio window, before the echo
          scan.push({ enc, dir, ...r });
          if (r.rate < 0.02 && marks.found === undefined) marks.found = scan.length - 1;
        }
      }
      await until(clock, (await clock()) + 0.4 * RATE);
    });
    log.stereoConfigScan = scan; // rate: stamps cleared per block (32 frames)
    expect(scan.every((row) => (row.rate as number) < 0.02), 'no guard refuses at any FLTR position').toBe(true);
    const hit = marks.found === undefined ? undefined : (scan[marks.found] as { from: number; to: number; enc: string; dir: number });
    log.stereoConfigFound = hit ?? 'none: a guard refused at every knob position of FLTR page 1';
    if (hit) log.stereoConfigSplit = expectSplitPair('config', cap, hit.from, hit.to, 440, 660);
  });

  // ---- the reader of the SHARC voice through the firmware: reverse, loop and a note an octave up, each set on SHOT's own page ----------
  // The file `r` is 3.6 s: tones A (440/660) for 1.2 s, tones B (880/1320) for 1.2 s, then silence.
  await phase('play-modes', async () => {
    await load('r');
    const overlay = async () => placeOf(await grid(session), 'play/slot', true) !== undefined;
    for (let i = 0; i < 2 && !(await overlay()); i++) await ui.tap('SRC');
    expect(await overlay(), "SHOT's controls are on the screen").toBe(true);
    const slots = deviceProfile('dn2').adapter!.machine!.param_slots!;
    const word = (position: number) => () => storedKnobWord(runtime, 'dn2', 1, position);
    const playWord = word(slots[3]!);
    const pitchWord = word(slots[4]!);
    /** PLAY is one stock unit for each value. The knob offers them in this order: REV, REV.L, FWD.L, FWD; its loops are 6 and 7 (src/shot_params.h). */
    const OFFERED = playOffered();
    const setPlay = async (mode: number) => {
      const at = async () => OFFERED.indexOf((await playWord()) >> 8);
      for (let i = 0; i < OFFERED.length && (await at()) !== OFFERED.indexOf(mode); i++)
        await turns.turnUntilMoved('ENC B', playWord, (await at()) < OFFERED.indexOf(mode) ? 4 : -4);
      expect((await playWord()) >> 8, 'PLAY is set').toBe(mode);
    };
    const note = async (name: string, seconds: number) => {
      const cap = await captureNote(runtime, path.join(artifacts, `play-${name}.wav`), async (clock) => {
        await until(clock, (await clock()) + seconds * RATE);
      });
      const from = cap.pressedAt!;
      /** Both outputs' two tones over [a, b) seconds after the press. */
      const at = (a: number, b: number) => ({
        a: Math.min(tone(cap.l, 440, from + a * RATE, from + b * RATE), tone(cap.r, 660, from + a * RATE, from + b * RATE)),
        b: Math.min(tone(cap.l, 880, from + a * RATE, from + b * RATE), tone(cap.r, 1320, from + a * RATE, from + b * RATE)),
      });
      expect(allFinite(cap.l) && allFinite(cap.r), `${name}: finite`).toBe(true);
      return at;
    };
    const out: Record<string, unknown> = {};
    log.playModes = out;

    await setPlay(0);
    const rev = await note('reverse', 3.6);
    out.reverse = { silent: rev(0.2, 1.0), first: rev(1.4, 2.2), last: rev(2.6, 3.4) };
    let text = JSON.stringify(out.reverse);
    expect(rev(0.2, 1.0).a + rev(0.2, 1.0).b, `reverse starts in the silent end ${text}`).toBeLessThan(AUDIBLE);
    expect(rev(1.4, 2.2).b, `reverse plays B first ${text}`).toBeGreaterThan(AUDIBLE);
    expect(rev(2.6, 3.4).a, `reverse plays A after B ${text}`).toBeGreaterThan(AUDIBLE);

    await setPlay(7);
    const loop = await note('loop', 4.8);
    out.loop = { a: loop(0.2, 1.0), b: loop(1.4, 2.2), again: loop(3.8, 4.6) };
    text = JSON.stringify(out.loop);
    expect(loop(0.2, 1.0).a, `the loop plays A ${text}`).toBeGreaterThan(AUDIBLE);
    expect(loop(1.4, 2.2).b, `the loop plays B ${text}`).toBeGreaterThan(AUDIBLE);
    expect(loop(3.8, 4.6).a, `the loop plays A again past the end of the sample ${text}`).toBeGreaterThan(AUDIBLE);

    await setPlay(3);
    await turns.turnTo('ENC A', pitchWord, 0x6000, { tolerance: 0x15 });
    // an octave up, both tones double: A is heard at 880/1320 for 0.6 s, B at 1760/2640, then the sample has ended
    const up = await captureNote(runtime, path.join(artifacts, 'play-octave.wav'), async (clock) => {
      await until(clock, (await clock()) + 2.6 * RATE);
    });
    const span = (x: Float32Array, hz: number, a: number, b: number) => tone(x, hz, up.pressedAt! + a * RATE, up.pressedAt! + b * RATE);
    out.octave = {
      al: span(up.l, 880, 0.1, 0.5), ar: span(up.r, 1320, 0.1, 0.5),
      bl: span(up.l, 1760, 0.7, 1.1), br: span(up.r, 2640, 0.7, 1.1),
      oldPitch: span(up.l, 440, 0.1, 0.5), end: span(up.l, 880, 2.0, 2.5) + span(up.l, 1760, 2.0, 2.5),
    };
    const o = out.octave as Record<string, number>;
    text = JSON.stringify(o);
    for (const k of ['al', 'ar', 'bl', 'br']) expect(o[k]!, `an octave up: ${k} ${text}`).toBeGreaterThan(AUDIBLE);
    expect(o.oldPitch!, `the original pitch is gone ${text}`).toBeLessThan(o.al! * 0.1);
    expect(o.end!, `silent after the end of the sample ${text}`).toBeLessThan(AUDIBLE / 4);
    await turns.turnTo('ENC A', pitchWord, 0x4000, { tolerance: 0x15 });
    await expectNoNewFault('play modes');
  });

  // Pan: which AMP page and encoder carries PAN is not known for the DN2 (params 61..72 are the AMP group, PAN is 71): try the candidates in turn and
  // stop at the first that moves the balance. The check is the movement, hard left against hard right.
  await phase('pan', async () => {
    expect(await api.select(file('s'), 0)).toBe(0);
    expect((await settle(0)).state).toBe(3);
    // Balance: the level of L against the level of R over both source tones (a stereo source is unaffected by which tone is in which channel).
    const balance = (cap: Capture, from: number, to: number) => {
      const l = tone(cap.l, 440, from, to) + tone(cap.l, 660, from, to);
      const r = tone(cap.r, 440, from, to) + tone(cap.r, 660, from, to);
      return { l, r, ratio: l / Math.max(r, 1e-9) };
    };
    // Run 1 found it: AMP page 2, encoder G (the other candidates did not move the balance).
    const candidates: [number, string][] = [
      [2, 'ENC G'],
      [1, 'ENC G'],
    ];
    const tried: Record<string, unknown>[] = [];
    for (const [page, enc] of candidates) {
      await ui.tap('FLTR');
      for (let i = 0; i < page; i++) await ui.tap('AMP');
      const marks: Record<string, number> = {};
      const cap = await captureNote(runtime, path.join(artifacts, `pan-${page}-${enc.slice(-1)}.wav`), async (clock) => {
        const t0 = await clock();
        await until(clock, t0 + 0.9 * RATE);
        marks.base = await clock();
        await turns.burst(enc, 40, -4);
        await ui.settle(100);
        await until(clock, (await clock()) + 0.1 * RATE);
        marks.left = await clock();
        await until(clock, marks.left + 0.5 * RATE);
        await turns.burst(enc, 40, 4);
        await ui.settle(100);
        await until(clock, (await clock()) + 0.1 * RATE);
        marks.right = await clock();
        await until(clock, marks.right + 0.5 * RATE);
      });
      const base = balance(cap, marks.base! - 0.5 * RATE, marks.base!);
      const left = balance(cap, marks.left!, marks.left! + 0.5 * RATE);
      const right = balance(cap, marks.right!, marks.right! + 0.5 * RATE);
      tried.push({ page, enc, base, left, right });
      if (left.ratio > right.ratio * 2 && left.ratio > base.ratio * 1.2 && right.ratio < base.ratio * 0.85) {
        log.pan = { page, enc, base, left, right };
        log.panTried = tried;
        return;
      }
    }
    log.panTried = tried;
    throw new Error(`no AMP candidate moved the balance: ${JSON.stringify(tried)}`);
  });

  // ---- 16 tracks at once, with a stock track beside SHOT ---------------------------------------------------------------------------
  // Track 16 keeps its stock machine while 15 tracks play SHOT, then takes SHOT too, so all 16 voice slots render it. The emulator has no deadline for a
  // DSP block: what is asked is that nothing faults, halts or stops the DSP's block count, not that the chip would be in time.
  await phase('sixteen-tracks', async () => {
    await load('t');
    /** The level of the stock track 16 on its own key: the louder peak of its first 0.6 s. */
    const stockAlone = async (name: string) => {
      const cap = await captureNote(
        runtime,
        path.join(artifacts, `${name}.wav`),
        async (clock) => {
          await until(clock, (await clock()) + 0.8 * RATE);
        },
        'TRIG 16',
      );
      const from = cap.pressedAt!;
      return Math.max(peakBetween(cap.l, from, from + 0.6 * RATE), peakBetween(cap.r, from, from + 0.6 * RATE));
    };
    /** Press the keys of `tracks` together and hold them for half a second; returns the DSP's stereo counters while they sound. */
    const together = async (name: string, tracks: number[]) => {
      let during: Awaited<ReturnType<typeof stereoDiag>> | undefined;
      const before = await link();
      const cap = await captureNote(runtime, path.join(artifacts, `${name}.wav`), async (clock) => {
        for (const t of tracks) await session.client.inputButton(session.key(`TRIG ${t}`), true);
        try {
          await until(clock, (await clock()) + 0.3 * RATE);
          during = await stereoDiag();
          await until(clock, (await clock()) + 0.2 * RATE);
        } finally {
          for (const t of tracks) await session.client.inputButton(session.key(`TRIG ${t}`), false);
        }
      });
      const after = await link();
      expect(after.beat, `${name}: the DSP's block count runs on`).toBeGreaterThan(before.beat);
      expect(after.nerr, `${name}: no link error`).toBe(before.nerr);
      expect(allFinite(cap.l) && allFinite(cap.r), `${name}: finite`).toBe(true);
      expect(onset(cap), `${name}: audible`).toBeGreaterThanOrEqual(0);
      await expectNoNewFault(name);
      return during!;
    };
    // TRIG 1 is held by the capture itself
    const others = Array.from({ length: 15 }, (_, i) => i + 2);
    /** The slots whose age is of the last two blocks. `seen` marks every slot whose voice returned stereo (a SHOT voice; a stock voice none), `stamps`
     * the ones that play as stereo: at most 8 of a block, the rest play R = L (the cap of the DN2 stereo stages, docs/design/dn2-stereo.md). */
    const fresh = (ages: number[]) => ages.filter((age) => age <= 2).length;
    const stockBefore = await stockAlone('stock-before');
    for (let track = 1; track <= 15; track++) await setTrackMachine(runtime, track, 'digikit/shot');
    const stockBeside = await stockAlone('stock-beside');
    const fifteen = await together('fifteen-and-stock', others);
    await setTrackMachine(runtime, 16, 'digikit/shot');
    const sixteen = await together('sixteen', others);
    log.sixteen = { stockBefore, stockBeside, fifteen, sixteen };
    expect(stockBefore, 'the stock track is audible').toBeGreaterThan(AUDIBLE);
    expect(Math.abs(stockBeside / stockBefore - 1), `the stock track sounds as before beside 15 SHOT tracks (${stockBefore}, ${stockBeside})`).toBeLessThan(0.02);
    expect(fresh(fifteen.seen), `15 SHOT voices render beside the stock voice ${JSON.stringify(fifteen.seen)}`).toBe(15);
    expect(fresh(sixteen.seen), `16 SHOT voices render ${JSON.stringify(sixteen.seen)}`).toBe(16);
    expect([fresh(fifteen.stamps), fresh(sixteen.stamps)], '8 of them as stereo').toEqual([8, 8]);
    expect([fifteen.nbad, sixteen.nbad], 'no stamp cleared by a guard').toEqual([0, 0]);
  });
});
