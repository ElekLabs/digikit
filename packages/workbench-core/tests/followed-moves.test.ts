// A module that digikit moves after an update: written down before the rename (card/kept-update.ts), followed on the way back
// (firmware/followed-moves.ts).
import { describe, expect, test } from 'vitest';
import { followMoves } from '../src/firmware/followed-moves.ts';
import { restorePackage } from '../src/firmware/package-restore.ts';
import { updatePackage } from '../src/firmware/package-update.ts';
import type { Begun } from '../src/firmware/update-state.ts';
import {
  brought,
  BUILD,
  cardStep,
  fakeDevice,
  MODULE,
  moduleOf,
  MOVED_MODULE,
  moveModule,
  packageOf,
  type Build,
  type Device,
} from './update-fake-device.ts';

const KEPT = 'digikit/update-old/modules/a.dkm';
const MOVED_KEPT = 'digikit/update-old/modules/tool/a.dkm';
const BEGUN: Begun = {
  to: 'new',
  complete: true,
  files: { [MODULE]: { old: 'old', ours: ['new'] } },
  left: { [MODULE]: 'new' },
  moves: [{ from: MODULE, to: MOVED_MODULE }],
};
const card = (...files: [string, string][]) => new Map(files);

describe('a move is followed', () => {
  test('when its file is at the new path only: the record and the old file go with it', () => {
    const out = followMoves(BEGUN, card([MOVED_MODULE, 'new'], [KEPT, 'old']));
    expect(out.begun.files).toEqual({ [MOVED_MODULE]: { old: 'old', ours: ['new'] } });
    expect(out.begun.left).toEqual({ [MOVED_MODULE]: 'new' });
    expect(out.renames).toEqual([{ rename: KEPT, to: MOVED_KEPT }]);
  });

  test('again to the same end, with nothing left to rename', () => {
    const now = card([MOVED_MODULE, 'new'], [MOVED_KEPT, 'old']);
    const out = followMoves(followMoves(BEGUN, now).begun, now);
    expect(out.begun.files).toEqual({ [MOVED_MODULE]: { old: 'old', ours: ['new'] } });
    expect(out.renames).toEqual([]);
  });

  test('over two moves', () => {
    const twice = { ...BEGUN, moves: [...BEGUN.moves!, { from: MOVED_MODULE, to: 'modules/fx/a.dkm' }] };
    const out = followMoves(twice, card(['modules/fx/a.dkm', 'new'], [KEPT, 'old']));
    expect(out.moved).toEqual([{ from: MODULE, to: 'modules/fx/a.dkm' }]);
  });

  test.each([
    ['the file is still at the old path', card([MODULE, 'new'], [KEPT, 'old'])],
    ['there is no file at either path', card([KEPT, 'old'])],
  ])('not when %s', (_, now) => {
    expect(followMoves(BEGUN, now)).toMatchObject({ begun: BEGUN, moved: [], renames: [] });
  });
});

const updated = async () => {
  const dev = fakeDevice();
  const pkg = brought();
  await updatePackage({ session: dev.session, pkg, check: () => {}, updateCardFiles: cardStep(dev, pkg) });
  return dev;
};
const update = (dev: Device, build: number, settle?: () => Promise<never>) => {
  const pkg = brought(packageOf(build as Build));
  return updatePackage({
    session: dev.session,
    pkg,
    check: () => {},
    updateCardFiles: cardStep(dev, pkg),
    settleCardFiles: settle,
  });
};
const back = (dev: Device, said: string[] = []) =>
  restorePackage({
    session: dev.session,
    check: () => {},
    proceed: async (lines) => !!said.push(...lines),
  });

test('with no kept update nothing is written down', async () => {
  const dev = fakeDevice();
  dev.stopAfter(0);
  await moveModule(dev);
  expect(dev.steps).toEqual([`rename ${MODULE} ${MOVED_MODULE}`]);
});

test('the move is written down before the rename, and a second run finishes a stopped one', async () => {
  const dev = await updated();
  dev.stopAfter(1);
  await expect(moveModule(dev)).rejects.toThrow('stopped');
  expect(dev.steps).toEqual(['put digikit/update']);
  expect(dev.card.has(MODULE)).toBe(true);
  dev.stopAfter(0);
  await moveModule(dev);
  expect(dev.steps).toEqual(['put digikit/update', `rename ${MODULE} ${MOVED_MODULE}`]);
});

test('the way back puts the old file where the module was moved to and says so', async () => {
  const dev = await updated();
  await moveModule(dev);
  const said: string[] = [];
  await back(dev, said);
  expect(said).toEqual([
    `Moved since the update: ${MODULE} to ${MOVED_MODULE}. The old file is put back at the new path.`,
  ]);
  expect(dev.card.get(MOVED_MODULE)).toEqual(moduleOf(BUILD.A));
  expect([...dev.card.keys()].filter((p) => p === MODULE || /^digikit\/(update|saved)/.test(p))).toEqual([]);
});

test('the next update takes the old files of a moved module away: none is saved', async () => {
  const dev = await updated();
  await moveModule(dev);
  await update(dev, BUILD.C);
  expect([...dev.card.keys()].filter((p) => p.startsWith('digikit/saved'))).toEqual([]);
});

test('an update that is active already is not failed by a card too full for a move', async () => {
  const dev = await updated();
  dev.state.free = 0;
  const out = await update(dev, BUILD.B, async () => {
    await moveModule(dev);
    throw new Error('the move went through');
  });
  expect(out.lines).toContain(
    'Card files: Not enough card space to move the module files. Nothing was changed. Remove Old Files gives more room.',
  );
});
