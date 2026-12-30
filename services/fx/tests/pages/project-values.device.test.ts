import { expect, test } from 'vitest';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { fxProfile } from '@digi/regression/runtime/device-data.ts';
import { FXR, rows } from '@digi/regression/runtime/dsp-state.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { pageKit } from '@digi/regression/runtime/fx-pages-ui.ts';
import {
  dkpOf,
  loadProject,
  type DirtyAnswer,
  ProjectLog,
  projectPaths,
  readStoreFile,
  saveProjectAs,
  savePanelProject,
  slotFile,
  type ProtocolRun,
} from '@digi/regression/runtime/project-kit.ts';
import { word } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
// The module fx values in the project's `.dkp` (docs/design/digikit-project.md section 9), on the rig of the project service's tests: the card holds the stock project and the store may be
// written, and the flows wait on PROJECT_SAVED and PROJECT_LOADED. The user's flow: values in two kits, the first save, save-as, loads of one and the other, a load that saves
// the open project on the way out, a restart and loads, and a load of the open project that drops a change. Every load must bring both kits' saved values. The part of the
// project is read from the file after the first save.
// The save, load and restart are firmware facts (the stock menus, the freeze of the image, the loader that runs in place); the rules of the part are host tests (services/fx/tests).

const GAIN = 'test/dyn-fx-gain';
const GAIN_B = 'test/dyn-fx-gain-b';
const DEBUG = 'digikit/debug';
/** The tag of fx's part in the file (`project_link::TAG`). */
const TAG = 3;
const STABLE_BLOCKS = 300;
const SAVED = [
  [0x2a00, 0x1c00],
  [0x6e00, 0x0a00],
] as const;
const CHANGED = [
  [0x0500, 0x7000],
  [0x1000, 0x3300],
] as const;
const MORE = [
  [0x3c00, 0x2400],
  [0x4800, 0x5400],
] as const;

/** The sections of a file's body (`u8 tag | u16 length | bytes`), by tag. */
const sectionsOf = (body: Buffer) => {
  const out = new Map<number, Buffer>();
  for (let at = 0; at + 3 <= body.length; ) {
    const length = body.readUInt16BE(at + 1);
    out.set(body[at]!, body.subarray(at + 3, at + 3 + length));
    at += 3 + length;
  }
  return out;
};

/** The entries of fx's part (docs/design/digikit-project.md section 9): `u8 version | u32 key | u8 known | u8 n | 8 x u16 defaults | n x (u8 kit | u8 mask | m x u16)`. */
const entriesOf = (part: Buffer) => {
  const out: { key: number; known: number; defaults: number[]; kits: { kit: number; mask: number; values: number[] }[] }[] = [];
  for (let at = 1; at < part.length; ) {
    const key = part.readUInt32BE(at);
    const known = part[at + 4]!;
    const n = part[at + 5]!;
    const defaults = Array.from({ length: 8 }, (_, w) => part.readUInt16BE(at + 6 + 2 * w));
    at += 22;
    const kits = [];
    for (let i = 0; i < n; i++) {
      const kit = part[at]!;
      const mask = part[at + 1]!;
      const m = [...Array(8).keys()].filter((w) => mask & (1 << w)).length;
      kits.push({ kit, mask, values: Array.from({ length: m }, (_, v) => part.readUInt16BE(at + 2 + 2 * v)) });
      at += 2 + 2 * m;
    }
    out.push({ key, known, defaults, kits });
  }
  return out;
};

cardRigs(
  'fx values in the project',
  {
    dsp: 'link',
    roots: rootsOf('rt-dynfx'),
    symbols: [...CARD_SYMBOLS, 'fx.rows'],
    initial: () => ({}),
    project: true,
    uploads: true,
    relaxFs: true,
    stallMs: 2000,
  },
  (run: CardRig) => {
    const profile = fxProfile(run.device);
    const fx = profile.fx;
    const spec = () => ({
      modules: [DEBUG, GAIN, GAIN_B],
      selection: [DEBUG, GAIN, GAIN_B].map((id) => run.mod(id).name),
      stableBlocks: STABLE_BLOCKS,
    });

    test('values changed in two kits are in the saved file and come back at a load, also after a restart', async () => {
      let rt: TestRuntime = await run.load('fx-project', spec());
      const usbOf =
        (r: TestRuntime): ProtocolRun =>
        (f) =>
          run.usb(r, f);
      let log = await ProjectLog.openBoot(usbOf(rt), rt.clock);
      await log.until('STABLE', () => true, { what: 'STABLE at the start' });
      const kit = () => pageKit(rt, profile);
      /** The live kit of pattern A01, which is current at the start; the kit of A0n lies `n - 1` strides behind it (finding 236 section 2). */
      const firstKit = await word(rt.session, fx.kit_ptr);
      const stride = rt.session.options.device === 'dn2' ? 0x5d71 : 0x5574;
      /** Pattern A0n: ends when its kit is the live kit. */
      const toPattern = async (n: number) => {
        await rt.ui.tap(`TRIG ${n}`, {
          held: 'PTN',
          until: {
            state: () => word(rt.session, fx.kit_ptr),
            done: (live) => live === firstKit + (n - 1) * stride,
            what: `the kit of pattern A0${n}`,
          },
        });
      };
      const put = async (values: readonly (readonly number[])[]) => {
        for (const [i, [first, mix]] of values.entries()) {
          await toPattern(i + 1);
          await kit().poke(fx.value_indices[0]!, first!);
          await kit().poke(fx.value_indices[7]!, mix!);
        }
      };
      const expectValues = async (values: readonly (readonly number[])[], why: string) => {
        for (const [i, [first, mix]] of values.entries()) {
          await toPattern(i + 1);
          const raw = [await kit().raw(0), await kit().raw(7)];
          expect(raw, `${why}: pattern A0${i + 1}`).toEqual([first, mix]);
        }
      };

      await put(SAVED);
      await savePanelProject(rt, { events: log, from: 0 });
      // the file holds the part: a section with our tag and bytes
      const paths = (await projectPaths(usbOf(rt))).filter((p) => p.endsWith('.dkp'));
      const file = slotFile(paths, 0);
      expect(file, `projects/001-<name>.dkp is in ${JSON.stringify(paths)}`).toBeDefined();
      const part = sectionsOf(Buffer.from(dkpOf(await run.usb(rt, (dk) => readStoreFile(dk, file!))).sections)).get(TAG);
      expect(part?.length, 'the file holds a part of fx').toBeGreaterThan(1);
      // the entry of the first effect lists the two kits we turned, with the values we poked (word 0 and MIX, the bits 0 and 7)
      const turned = entriesOf(part!).flatMap((e) => e.kits).toSorted((a, b) => a.kit - b.kit);
      expect(
        turned.map((k) => [k.mask, ...k.values]),
        'the part lists both kits with their values',
      ).toEqual(SAVED.map(([first, mix]) => [0x81, first, mix]));

      const load = (slot: number, from: number, dirty: DirtyAnswer = 'discard') =>
        loadProject(rt, slot, { events: log, from, saved: [0, 1], dirty });

      // another project (slot 2) with other values; the load of project 1 from there brings the saved ones back, the load of project 2 its own
      await put(CHANGED);
      await saveProjectAs(rt, 1, { events: log, from: 0 });
      // the jump number of row 0's control word: a new one makes the DSP's smoother take the row's words at once instead of gliding (fx-smooth.inc)
      const jump = async () => (await rows(rt.session, run.plan, 1))[0]![FXR.CONTROL]! >>> 8;
      const jumpBefore = await jump();
      await load(0, 1);
      expect(await jump(), 'a loaded project makes the knobs jump').toBeGreaterThan(jumpBefore);
      await expectValues(SAVED, 'after the load of project 1');
      await load(1, 0);
      await expectValues(CHANGED, 'after the load of project 2');

      // "save before loading": one stock flow saves the open project and loads the other; the change must be in the saved project's file
      await put(MORE);
      await load(0, 1, 'save');
      await expectValues(SAVED, 'after the save of project 2 and the load of project 1');
      await load(1, 0);
      await expectValues(MORE, 'after the load of project 2, saved on the way out');

      // restart: the card and its project files stay; the firmware starts on a project that is in no slot
      rt = await run.restart(rt);
      log = await ProjectLog.openBoot(usbOf(rt), rt.clock);
      await log.until('STABLE', () => true, { what: 'STABLE after the restart' });
      await load(0, 0);
      await expectValues(SAVED, 'after the restart and the load of project 1');
      await load(1, 0);
      await expectValues(MORE, 'after the restart and the load of project 2');

      // the load of the open project drops the change and brings the saved values back
      await put(SAVED);
      await load(1, 1, 'reload');
      await expectValues(MORE, 'after the load of the open project');
    });
  },
);
