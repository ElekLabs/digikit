// A model of the update without a flash: every short sequence of what a user, a Workbench, another Workbench and the device can do, and seeded longer
// ones, on a fake card. After each step the invariants of docs/design/update-without-flash.md are checked; a failure is printed as short as found.
import { DkError } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { packageOffer } from '../src/firmware/package-offer.ts';
import { removeOldFiles } from '../src/firmware/package-remove.ts';
import { restorePackage } from '../src/firmware/package-restore.ts';
import { updatePackage } from '../src/firmware/package-update.ts';
import { SYSTEM_PACKAGE_PATH } from '../src/runtime/system-package.ts';
import {
  BUILD,
  brought,
  cardStep,
  fakeDevice,
  FLAVOUR,
  hashOf,
  MODULE,
  moduleOf,
  packageOf,
  SERVICE,
  serviceOf,
  userModule,
  type Build,
  type Device,
  type Flavour,
} from './update-fake-device.ts';

const RECORD = 'digikit/update';
const OLD = 'digikit/update-old/';
const livePath = (kept: string) => (kept === `${OLD}system.dksp` ? SYSTEM_PACKAGE_PATH : kept.slice(OLD.length));

interface World {
  dev: Device;
  /** The package that ran when the open update began; its file and the card files of then must not be lost before the new ones work. */
  old?: string;
  /** The package that the last update brought. */
  to?: string;
  /** A package too old to say its hash ran while another one lay on the card: nobody can tell what ran. */
  unknown?: boolean;
  held: Set<string>;
  /** Files of the user and of another Workbench, put on the card while an update is open: never lost. */
  mine: Set<string>;
  users: number;
  confirming: boolean;
  broken: string[];
}

const hashAt = (dev: Device, path: string) => {
  const bytes = dev.card.get(path);
  return bytes && hashOf(bytes);
};

function world(): World {
  const w: World = { dev: fakeDevice(), held: new Set(), mine: new Set(), users: 0, confirming: false, broken: [] };
  w.dev.onLost((hash, path) => {
    if (w.mine.has(hash) && !w.unknown) w.broken.push('A: a file that the update did not bring is deleted');
    if (!w.held.has(hash)) return;
    if (path.startsWith(OLD) && !w.dev.card.has(livePath(path)))
      w.broken.push('A: the only copy of a file is deleted and nothing takes its place');
    else if (!w.confirming && !newWorks(w))
      w.broken.push('C: an old file is deleted before the new package and its modules work');
    // the removal is decided with its first file: the rest of it may follow, also after a cut
    else w.held.clear();
  });
  return w;
}

const newWorks = ({ dev, old, to }: World) => dev.loads() && (to === old || hashOf(dev.state.running) !== old);

/** The one state where nobody can tell what ran (the design says so): the invariants about the old package are not asked in it. */
function noteUnknown(w: World) {
  const running = w.dev.running();
  if (running?.[0] === BUILD.H && hashAt(w.dev, SYSTEM_PACKAGE_PATH) !== hashOf(running)) w.unknown = true;
}

/**
 * D: while an update is open, the old package stays the old one as long as it is on the card. When it is gone, the package that runs from the card
 * is the old one from then on.
 */
function adopt(w: World) {
  const running = w.dev.running();
  const live = hashAt(w.dev, SYSTEM_PACKAGE_PATH);
  noteUnknown(w);
  const kept = [live, hashAt(w.dev, `${OLD}system.dksp`)];
  if (!running || (w.old && kept.includes(w.old)) || hashOf(running) !== live) return;
  w.old = live;
  w.held.add(live);
  w.mine.delete(live);
}

/** What an update begins with: taken when no update is open. */
function begin(w: World) {
  // an update that was cut in its removal of old files is complete: they may go, and this is a new one
  const done = !!w.to && w.dev.loads() && hashOf(w.dev.state.running) === w.to;
  if (done) w.held.clear();
  if (w.dev.card.has(RECORD) && !done) return adopt(w);
  const running = w.dev.running();
  w.old = running && hashOf(running);
  w.unknown = false;
  noteUnknown(w);
  w.held = new Set([SERVICE, MODULE].flatMap((p) => hashAt(w.dev, p) ?? []));
  if (w.old && hashAt(w.dev, SYSTEM_PACKAGE_PATH) === w.old) w.held.add(w.old);
  if (!done) w.mine = new Set();
}

/** A change by the user or another Workbench: what it destroys is theirs to destroy. */
function theirs(w: World, path: string, bytes: Uint8Array | undefined) {
  const before = hashAt(w.dev, path);
  if (bytes) w.dev.card.set(path, bytes);
  else w.dev.card.delete(path);
  if (before && ![...w.dev.card.keys()].some((p) => hashAt(w.dev, p) === before)) {
    w.held.delete(before);
    w.mine.delete(before);
  }
  // a second copy of an old file is that file
  if (bytes && w.dev.card.has(RECORD) && !w.held.has(hashOf(bytes))) w.mine.add(hashOf(bytes));
}

/** `take` is told the paths that the card step is about to replace. */
const update = (dev: Device, bytes: Uint8Array, take: (paths: string[]) => void = () => {}) =>
  updatePackage({
    session: dev.session,
    pkg: brought(bytes),
    check: () => {},
    updateCardFiles: (replacing) =>
      cardStep(
        dev,
        bytes[0] as Build,
      )(async (paths) => {
        take(paths);
        await replacing(paths);
      }),
  });
const back = (dev: Device) => restorePackage({ session: dev.session, check: () => {} });
const offer = (dev: Device) => packageOffer(dev.session, brought());

interface Op {
  name: string;
  /** The package that this run brings. */
  brings?: Uint8Array;
  run(w: World): Promise<void>;
  /** A run of the Workbench under test, to be repeated at the end. */
  repeat?: (w: World) => Promise<unknown>;
}

/**
 * A file of the user that the card step replaces, where no file is kept yet, is an old file like any other. Where one is kept already, the user's
 * file must stay on the card.
 */
const taken = (w: World) => (paths: string[]) => {
  for (const path of paths) {
    const hash = hashAt(w.dev, path);
    if (!hash || w.dev.card.has(`${OLD}${path}`) || !w.mine.delete(hash)) continue;
    w.held.add(hash);
  }
};

/** One run of the Workbench under test; `build` is what it brings. `resolved`: it ended without an error. */
async function workbench(w: World, run: () => Promise<unknown>, bytes?: Uint8Array) {
  if (bytes) w.to = hashOf(bytes);
  let resolved = true;
  try {
    await run();
  } catch (e) {
    resolved = false;
    if (e instanceof TypeError || e instanceof ReferenceError) throw e;
    if (e instanceof DkError && (e.status === 'E_PATH' || e.status === 'E_NOFILE'))
      w.broken.push('the Workbench asked for a change that the card refuses');
    const space = e instanceof Error && e.message.includes('card space');
    if (space && bytes && allThere(w, bytes)) w.broken.push('refused for room although the files are on the card');
  }
  const left = [...w.dev.card.keys(), ...w.dev.state.folders].some((p) => p.startsWith('digikit/update-'));
  // another Workbench can leave a staged folder behind that no record names; this one leaves nothing
  if (resolved && !w.dev.card.has(RECORD) && left) w.broken.push('something of an update is left with no record');
  if (resolved)
    for (const path of w.dev.card.keys())
      if (path.startsWith(OLD) && !w.dev.card.has(livePath(path)))
        w.broken.push(`B: a kept file was left away from its empty place (${livePath(path)})`);
}

/** The package that was refused and every card file of its build are on the card already. */
const allThere = ({ dev }: World, bytes: Uint8Array) =>
  [SYSTEM_PACKAGE_PATH, 'digikit/update-new/system.dksp'].some((p) => hashAt(dev, p) === hashOf(bytes)) &&
  hashAt(dev, SERVICE) === hashOf(serviceOf(bytes[0] as Build)) &&
  hashAt(dev, MODULE) === hashOf(moduleOf(bytes[0] as Build));

const updateOp = (name: string, build: Build, flavour: Flavour = FLAVOUR.good): Op => {
  const brings = packageOf(build, flavour);
  const run = (w: World) => update(w.dev, brings, taken(w));
  return {
    name,
    brings,
    repeat: run,
    async run(w) {
      w.dev.stopAfter(0);
      begin(w);
      await workbench(w, () => run(w), brings);
    },
  };
};
const backOp: Op = {
  name: 'way back',
  repeat: (w) => back(w.dev),
  async run(w) {
    w.dev.stopAfter(0);
    await workbench(w, () => back(w.dev));
  },
};
const removeOp: Op = {
  name: 'remove old files',
  repeat: (w) => removeOldFiles({ session: w.dev.session }),
  async run(w) {
    w.dev.stopAfter(0);
    w.confirming = true;
    await workbench(w, () => removeOp.repeat!(w));
    w.confirming = false;
  },
};
/** The same run, stopped after its n-th change of the card, or with a busy answer to it. */
const broken = (op: Op, how: 'stopped after' | 'busy at', n: number): Op => ({
  name: `${op.name}, ${how} change ${n}`,
  brings: op.brings,
  repeat: op.repeat,
  async run(w) {
    if (op.brings) begin(w);
    w.confirming = op === removeOp;
    if (how === 'busy at') w.dev.busyAt(n);
    else w.dev.stopAfter(n);
    await workbench(w, () => op.repeat!(w), op.brings);
    w.confirming = false;
    w.dev.stopAfter(0);
  },
});
const plain = (name: string, run: (w: World) => void): Op => ({ name, run: async (w) => run(w) });

/** Another Workbench, which knows no record, writes a package and may restart. */
const otherInstall = (name: string, build: Build, restart: boolean) =>
  plain(name, (w) => {
    w.dev.stopAfter(0);
    theirs(w, SYSTEM_PACKAGE_PATH, packageOf(build));
    w.dev.state.counterFull = false;
    if (restart) w.dev.restart();
  });

const toB = updateOp('update to B', BUILD.B);
const BASE: Op[] = [
  toB,
  updateOp('update to C', BUILD.C),
  updateOp('update to B that does not start', BUILD.B, FLAVOUR.noStart),
  updateOp('update to B that hangs', BUILD.B, FLAVOUR.hangs),
  updateOp('update to B that refuses a service', BUILD.B, FLAVOUR.refuses),
  backOp,
  removeOp,
  plain('the user installs a newer module', (w) => theirs(w, MODULE, userModule(++w.users, true))),
  plain('the user installs another module', (w) => theirs(w, MODULE, userModule(++w.users, false))),
  plain('the user deletes the module', (w) => theirs(w, MODULE, undefined)),
  otherInstall('another Workbench installs O', BUILD.O, true),
  otherInstall('another Workbench installs an older package without a hash', BUILD.H, true),
  otherInstall('another Workbench copies O and does not restart', BUILD.O, false),
  plain('power cycle', (w) => w.dev.powerCycle()),
  plain('the card is nearly full', (w) => (w.dev.state.free = 1)),
];
const CUTS = Array.from({ length: 16 }, (_, i) => i + 1);
const OPS: Op[] = [
  ...BASE,
  ...CUTS.map((n) => broken(toB, 'stopped after', n)),
  ...CUTS.slice(0, 8).map((n) => broken(backOp, 'stopped after', n)),
  ...CUTS.slice(0, 6).map((n) => broken(removeOp, 'stopped after', n)),
  ...CUTS.slice(0, 10).map((n) => broken(toB, 'busy at', n)),
];

/** The steps of the Workbench under test: only these delete, so only they end a sequence of three. */
const RUNS = BASE.filter((op) => op.repeat);

/** After a power cycle: a digikit runs, or the way back is offered and right, or a sentence says what to do. */
async function usable(w: World) {
  const dev = w.dev.clone();
  dev.powerCycle();
  if (dev.state.hung) dev.powerCycle();
  const said = await offer(dev);
  const oldOnCard =
    !!w.old && w.old !== w.to && [SYSTEM_PACKAGE_PATH, `${OLD}system.dksp`].some((p) => hashAt(dev, p) === w.old);
  if (!dev.running()) {
    if (!said.install && !said.back) w.broken.push('E: nothing runs and nothing is offered');
    if (oldOnCard && dev.card.has(RECORD) && !said.back) w.broken.push('E: nothing runs and no way back is offered');
  } else if (said.back && !said.remove && !w.unknown && dev.loads()) {
    const running = dev.state.running;
    if (hashOf(running) !== w.old && (running[0] === BUILD.O || running[0] === BUILD.H))
      w.broken.push('E: another package works and the old one can only be put over it');
  }
  if (!said.back) return;
  try {
    await back(dev);
  } catch {
    w.broken.push('E: the offered way back fails');
    return;
  }
  const now = dev.running();
  if (!now) w.broken.push('E: the offered way back leaves nothing running');
  else if (!w.unknown && !w.dev.ran.has(hashOf(now))) w.broken.push('D: the way back brings a package that never ran');
}

/** A second run of the same step changes nothing. */
async function settles(w: World, op: Op) {
  if (!op.repeat) return;
  const again = async () => {
    w.dev.stopAfter(0);
    w.confirming = op.name.startsWith(removeOp.name);
    await workbench(w, () => op.repeat!(w), op.brings);
  };
  const seen = () =>
    JSON.stringify([[...w.dev.card.keys()].toSorted().map((p) => [p, hashAt(w.dev, p)]), w.dev.running()]);
  await again();
  await again();
  const before = seen();
  await again();
  if (seen() !== before) w.broken.push('repeat: the same step again does not end in one state');
}

/**
 * The first broken invariant of a sequence. Whether the device is `usable` is asked after the last step, or after `everyStep`: the shorter
 * sequences are all run on their own.
 */
async function check(ops: readonly Op[], everyStep: boolean): Promise<string | undefined> {
  const w = world();
  for (const [i, op] of ops.entries()) {
    await op.run(w);
    if (everyStep || i === ops.length - 1) await usable(w);
    if (w.broken.length) return w.broken[0];
  }
  await settles(w, ops.at(-1)!);
  return w.broken[0];
}

/** The shortest failing sequence for each kind of failure. */
function shortest() {
  const found = new Map<string, string[]>();
  return {
    async try(ops: readonly Op[], everyStep = false) {
      const why = await check(ops, everyStep);
      if (!why) return;
      let least = [...ops];
      for (let i = 0; i < least.length;) {
        const fewer = least.toSpliced(i, 1);
        const still = fewer.length ? await check(fewer, true) : undefined;
        if (still === why) least = fewer;
        else i++;
      }
      const held = found.get(why);
      if (!held || least.length < held.length)
        found.set(
          why,
          least.map((o) => o.name),
        );
    },
    report: () => [...found].map(([why, ops]) => `${why}\n    ${ops.join('\n    ')}`).toSorted(),
  };
}

function random(seed: number) {
  let x = seed;
  return (n: number) => {
    x = (Math.imul(x, 1664525) + 1013904223) >>> 0;
    return (x >>> 8) % n;
  };
}

const RANDOM = 2000;

test('every short sequence and many long ones keep the invariants', async () => {
  const failures = shortest();
  let sequences = 0;
  const run = async (ops: Op[], everyStep?: boolean) => {
    sequences++;
    await failures.try(ops, everyStep);
  };
  for (const a of OPS) await run([a]);
  for (const a of OPS) for (const b of OPS) await run([a, b]);
  for (const a of OPS) for (const b of BASE) for (const c of RUNS) await run([a, b, c]);
  const pick = random(1);
  for (let i = 0; i < RANDOM; i++)
    await run(
      Array.from({ length: 4 + pick(4) }, () => OPS[pick(OPS.length)]!),
      true,
    );
  console.log(`${sequences} sequences`);
  expect(failures.report()).toEqual([]);
}, 120_000);
