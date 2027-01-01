// A model of the update without a flash: every short sequence of what a user, a Workbench, another Workbench and the device can do, with a stop or a
// busy answer at every change of each run, and seeded longer ones, on a fake card. Every step has to end as it should: a run that nothing disturbed
// succeeds, a disturbed one fails only in a way that its disturbance explains. The invariants of docs/design/update-without-flash.md are checked
// after each. A failure is printed as short as found.
import { DkError } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { packageOffer } from '../src/firmware/package-offer.ts';
import { removeOldFiles } from '../src/firmware/package-remove.ts';
import { restorePackage } from '../src/firmware/package-restore.ts';
import { PackageNotStartedError, updatePackage, type PackageUpdateResult } from '../src/firmware/package-update.ts';
import { SYSTEM_PACKAGE_PATH } from '../src/runtime/system-package.ts';
import {
  BUILD,
  brought,
  cardStep,
  FLAVOUR,
  hashOf,
  MODULE,
  newDevice,
  packageOf,
  userModule,
  type Build,
  type Device,
  type Flavour,
} from './update-fake-device.ts';

const RECORD = 'digikit/update';
const OLD = 'digikit/update-old/';
const OLD_PACKAGE = `${OLD}system.dksp`;
const livePath = (kept: string) => (kept === OLD_PACKAGE ? SYSTEM_PACKAGE_PATH : kept.slice(OLD.length));
/** How often the words for a package that did not start say to turn the device off and on. */
const TOLD = Number(/at most (\d+)/.exec(new PackageNotStartedError(true).message)?.[1] ?? 1);

/** How often each thing happened, over all sequences: a model that never does one of them proves nothing about it. */
const seen = new Map<string, number>();
const count = (what: string) => void seen.set(what, (seen.get(what) ?? 0) + 1);

interface World {
  dev: Device;
  /** The package that the way back has to bring: the one that ran when the open update began. */
  old?: string;
  /** The package that the last update brought. */
  to?: string;
  /** Every package that an update of the open one brought: each is a new one. */
  brought: Set<string>;
  /**
   * A copy that lay on the card while a package without a hash ran another one, with no old file to tell them apart: nothing can, so it is taken
   * for the old one. Only this one file is left out of rules A and D.
   */
  stranger?: string;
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
const runs = (dev: Device) => {
  const bytes = dev.running();
  return bytes && hashOf(bytes);
};
/** The hash that the running package reports. */
const reports = (dev: Device) =>
  dev.running() && !dev.state.hashless.has(dev.state.running[0]!) ? hashOf(dev.state.running) : undefined;
const leftOver = (dev: Device) =>
  [...dev.card.keys(), ...dev.state.folders].some((p) => p.startsWith('digikit/update-'));

function world(hashlessA: boolean): World {
  const w: World = {
    dev: newDevice({ hashlessA }),
    brought: new Set(),
    held: new Set(),
    mine: new Set(),
    users: 0,
    confirming: false,
    broken: [],
  };
  w.dev.onLost((hash, path, by) => {
    // the file of the package that runs is replaced only by the next package: written over it, or swapped into its place
    if (hash === runs(w.dev) && by === 'delete' && path !== SYSTEM_PACKAGE_PATH)
      w.broken.push('C: the package that runs is deleted');
    if (w.mine.has(hash) && hash !== w.stranger) w.broken.push('A: a file that the update did not bring is deleted');
    if (!w.held.has(hash)) return;
    if (path.startsWith(OLD) && !w.dev.card.has(livePath(path)))
      w.broken.push('A: the only copy of a file is deleted and nothing takes its place');
    else if (!(w.confirming ? keptRuns(w) : newRuns(w) && w.dev.loads()))
      w.broken.push('C: an old file is deleted before the new package and its modules work');
  });
  return w;
}

/** A new package runs: only a reported hash says so. */
const newRuns = (w: World) => w.brought.has(reports(w.dev) ?? '');

/** What the user may keep: another package than the old one, which says which it is. */
const keptRuns = ({ dev, old, to }: World) => !!reports(dev) && (to === old || reports(dev) !== old);

const oldOnCard = ({ dev, old }: World) =>
  !!old && [SYSTEM_PACKAGE_PATH, OLD_PACKAGE].some((p) => hashAt(dev, p) === old);

/** The one state where nobody can tell what ran (the design says so). */
function noteStranger(w: World) {
  const { dev } = w;
  const live = hashAt(dev, SYSTEM_PACKAGE_PATH);
  if (dev.running() && !reports(dev) && live && live !== runs(dev)) w.stranger = live;
}

/**
 * D: while an update is open, the old package stays the old one as long as it is on the card. When it is gone, the package that runs from the card
 * is the old one from then on.
 */
function adopt(w: World) {
  // the old one, or the copy that is taken for it, is still there
  const kept = [hashAt(w.dev, SYSTEM_PACKAGE_PATH), hashAt(w.dev, OLD_PACKAGE)];
  if (oldOnCard(w) || (w.stranger && kept.includes(w.stranger))) return;
  noteStranger(w);
  const live = hashAt(w.dev, SYSTEM_PACKAGE_PATH);
  if (!live || runs(w.dev) !== live) return;
  w.old = live;
  w.held.add(live);
  w.mine.delete(live);
}

/** What an update begins with: taken when no update is open. */
function begin(w: World) {
  // an update that was cut in its removal of old files is complete: they may go, and this is a new one
  const done = !!w.to && w.dev.loads() && reports(w.dev) === w.to && hashAt(w.dev, SYSTEM_PACKAGE_PATH) === w.to;
  if (done) w.held.clear();
  if (w.dev.card.has(RECORD) && !done) return adopt(w);
  w.brought = new Set();
  w.old = runs(w.dev);
  w.stranger = undefined;
  noteStranger(w);
  w.held = new Set([...w.dev.card.keys()].filter((p) => !p.startsWith('digikit/')).map((p) => hashAt(w.dev, p)!));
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

/** A run of the Workbench under test. */
interface Job {
  name: string;
  brings?: Uint8Array;
  run(w: World): Promise<{ lines: string[]; changed?: boolean }>;
  /** Whether an error of an undisturbed run says something true. */
  refuses(w: World, error: unknown): boolean;
  /** What is wrong with the card and the device after an undisturbed run that did not fail. */
  wrong(w: World, out: { lines: string[]; changed?: boolean }): string | undefined;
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

const update = (w: World, bytes: Uint8Array): Promise<PackageUpdateResult> => {
  const pkg = brought(bytes);
  return updatePackage({
    session: w.dev.session,
    pkg,
    check: () => {},
    updateCardFiles: (replacing) =>
      cardStep(w.dev, pkg)(
        replacing &&
          (async (paths) => {
            taken(w)(paths);
            await replacing(paths);
          }),
        // the step for the package that runs names no paths ahead: each file it uploads is taken the same way
        replacing ? undefined : (e) => void (e.event === 'upload' && taken(w)([String(e.path)])),
      ),
  });
};

const updateJob = (name: string, build: Build, flavour: Flavour = FLAVOUR.good): Job => {
  const brings = packageOf(build, flavour);
  return {
    name,
    brings,
    run: (w) => update(w, brings),
    refuses: (_, e) =>
      (flavour === FLAVOUR.noStart || flavour === FLAVOUR.hangs) && e instanceof PackageNotStartedError,
    wrong(w, out) {
      // the same package that did not start last time is not started again without a word
      const again = out.changed === false && !w.dev.running() && hashAt(w.dev, SYSTEM_PACKAGE_PATH) === hashOf(brings);
      if (again) return undefined;
      if (runs(w.dev) !== hashOf(brings)) return 'an update ended and its package does not run';
      if (w.dev.loads() && (w.dev.card.has(RECORD) || leftOver(w.dev))) return 'an update ended with old files left';
      return undefined;
    },
  };
};

const says = (error: unknown, words: string) => error instanceof Error && error.message.includes(words);

const backJob: Job = {
  name: 'way back',
  run: (w) => restorePackage({ session: w.dev.session, check: () => {} }),
  refuses: (w, e) => says(e, 'no old system package') && !(w.dev.card.has(RECORD) && w.old !== w.to && oldOnCard(w)),
  wrong(w, out) {
    if (out.lines.some((l) => l.startsWith('Not put back'))) return undefined;
    if (w.dev.card.has(RECORD) || leftOver(w.dev)) return 'a way back ended with something left';
    if (w.old && runs(w.dev) !== w.old && runs(w.dev) !== w.stranger) return 'a way back ended without the old package';
    return undefined;
  },
};

/** Another package than the old one runs from the card and says so: the user can keep it. */
const canKeep = (w: World) =>
  w.dev.card.has(RECORD) &&
  !!reports(w.dev) &&
  reports(w.dev) !== w.old &&
  reports(w.dev) === hashAt(w.dev, SYSTEM_PACKAGE_PATH);

const removeJob: Job = {
  name: 'remove old files',
  async run(w) {
    w.confirming = true;
    try {
      return await removeOldFiles({ session: w.dev.session });
    } finally {
      w.confirming = false;
    }
  },
  refuses: (w, e) =>
    (says(e, 'no old files') && !w.dev.card.has(RECORD)) || (says(e, 'old files are kept') && !canKeep(w)),
  wrong: (w) => (w.dev.card.has(RECORD) || leftOver(w.dev) ? 'a removal ended with old files left' : undefined),
};

type How = 'stopped' | 'busy';
interface Step {
  name: string;
  job?: Job;
  act?: (w: World) => void;
  /** Stopped after the n-th change of the run, or answered busy at it. */
  cut?: { how: How; n: number };
}

/** The errors inside one another. */
function* chain(error: unknown): Generator<unknown> {
  for (let e = error; e !== undefined; e = (e as { cause?: unknown }).cause) yield e;
}

/** The package that was refused and every card file of its build are on the card already. */
const allThere = ({ dev }: World, bytes: Uint8Array) =>
  [SYSTEM_PACKAGE_PATH, 'digikit/update-new/system.dksp'].some((p) => hashAt(dev, p) === hashOf(bytes)) &&
  hashAt(dev, MODULE) === hashOf(Uint8Array.of(20 + bytes[0]!));

/** One run; returns how many changes it made and whether its stop happened. */
async function run(w: World, job: Job, cut?: Step['cut']) {
  const { dev } = w;
  const before = { hung: dev.state.hung, full: dev.state.free < 1000 };
  dev.stopAfter(0);
  if (cut?.how === 'stopped') dev.stopAfter(cut.n);
  if (cut?.how === 'busy') dev.busyAt(cut.n);
  if (job.brings) {
    begin(w);
    w.to = hashOf(job.brings);
    w.brought.add(w.to);
  }
  count(`run: ${job.name}`);
  let out: Awaited<ReturnType<Job['run']>> | undefined;
  let error: unknown;
  try {
    out = await job.run(w);
  } catch (e) {
    error = e;
  }
  const changes = dev.changes();
  if (changes.hit) count(`${cut!.how}: ${job.name}`);
  if (!out) {
    const errors = [...chain(error)];
    const explained =
      (changes.hit && cut!.how === 'stopped' && errors.some((e) => says(e, 'stopped'))) ||
      (changes.hit && cut!.how === 'busy' && errors.some((e) => e instanceof DkError && e.status === 'E_BUSY')) ||
      (before.full && errors.some((e) => says(e, 'card space') || (e instanceof DkError && e.status === 'E_FULL'))) ||
      (before.hung && errors.some((e) => e instanceof DkError && e.kind === 'timeout')) ||
      job.refuses(w, error);
    if (!explained) w.broken.push(`${job.name} failed: ${String(error)}`);
    if (errors.some((e) => says(e, 'card space')) && job.brings && allThere(w, job.brings))
      w.broken.push('refused for room although the files are on the card');
  } else {
    const why = job.wrong(w, out);
    if (why) w.broken.push(why);
    if (!w.dev.card.has(RECORD) && leftOver(dev)) w.broken.push('something of an update is left with no record');
  }
  // B: after a run that resolved, and after the next one that nothing disturbs, whatever it answers. A file that the way back names as not put
  // back waits for the run after.
  const left = out?.lines.some((l) => l.startsWith('Not put back'));
  if ((out || (!changes.hit && !before.hung)) && !left)
    for (const path of dev.card.keys())
      if (path.startsWith(OLD) && !dev.card.has(livePath(path)))
        w.broken.push(`B: a kept file was left away from its empty place (${livePath(path)})`);
  // the update is over: what it held is no longer old
  if (!dev.card.has(RECORD)) w.held.clear();
  dev.stopAfter(0);
  return changes;
}

const toB = updateJob('update to B', BUILD.B);
const JOBS: Job[] = [
  toB,
  updateJob('update to C', BUILD.C),
  updateJob('update to B that does not start', BUILD.B, FLAVOUR.noStart),
  updateJob('update to B that hangs', BUILD.B, FLAVOUR.hangs),
  updateJob('update to B that refuses a service', BUILD.B, FLAVOUR.refuses),
  backJob,
  removeJob,
];
const RUNS: Step[] = JOBS.map((job) => ({ name: job.name, job }));

/** Another Workbench, which knows no record, writes a package and may restart. */
const otherInstall = (name: string, build: Build, restart: boolean): Step => ({
  name,
  act(w) {
    theirs(w, SYSTEM_PACKAGE_PATH, packageOf(build));
    w.dev.state.counter = 0;
    if (restart) w.dev.powerCycle();
  },
});

const EVENTS: Step[] = [
  { name: 'the user installs a newer module', act: (w) => theirs(w, MODULE, userModule(++w.users, true)) },
  { name: 'the user installs an older module', act: (w) => theirs(w, MODULE, userModule(++w.users, false)) },
  { name: 'the user deletes the module', act: (w) => theirs(w, MODULE, undefined) },
  otherInstall('another Workbench installs O', BUILD.O, true),
  otherInstall('another Workbench installs an older package without a hash', BUILD.H, true),
  otherInstall('another Workbench copies O and does not restart', BUILD.O, false),
  { name: 'power cycle', act: (w) => w.dev.powerCycle() },
  { name: 'the card is full', act: (w) => (w.dev.state.free = 1) },
];
const BASE: Step[] = [...RUNS, ...EVENTS];

/** After a power cycle: a digikit runs, or the way back is offered and right, or a sentence says what to do. */
async function usable(w: World) {
  const dev = w.dev.clone();
  dev.powerCycle();
  for (let i = 0; i < TOLD && dev.state.hung; i++) dev.powerCycle();
  if (dev.state.hung) {
    w.broken.push('E: what the message says does not end the hang');
    return;
  }
  const said = await packageOffer(dev.session, brought());
  const there = w.old !== w.to && [SYSTEM_PACKAGE_PATH, OLD_PACKAGE].some((p) => !!w.old && hashAt(dev, p) === w.old);
  if (!dev.running()) {
    if (!said.install && !said.back) w.broken.push('E: nothing runs and nothing is offered');
    if (there && dev.card.has(RECORD) && !said.back) w.broken.push('E: nothing runs and no way back is offered');
  } else if (said.back && !said.remove && dev.loads() && runs(dev) !== w.old && runs(dev) !== w.stranger) {
    // another package works: the user keeps it (it says which it is), or is told to install one
    const other = dev.state.running[0];
    if ((other === BUILD.O && reports(dev)) || (other === BUILD.H && !said.install))
      w.broken.push('E: another package works and the old one can only be put over it');
  }
  if (!said.back) return;
  try {
    await restorePackage({ session: dev.session, check: () => {} });
  } catch (e) {
    w.broken.push(`E: the offered way back fails: ${String(e)}`);
    return;
  }
  const now = runs(dev);
  if (!now) w.broken.push('E: the offered way back leaves nothing running');
  else if (now !== w.stranger && !w.dev.ran.has(now)) w.broken.push('D: the way back brings a package that never ran');
}

function ending(w: World) {
  const { dev } = w;
  if ([...dev.card.keys()].some((p) => p.startsWith('digikit/saved'))) count('end: a file saved');
  if (!dev.card.has(RECORD)) return count('end: no record');
  if (dev.state.hung) return count('end: a record, the device hangs');
  if (!dev.running()) return count('end: a record, nothing runs');
  const live = hashAt(dev, SYSTEM_PACKAGE_PATH);
  if (reports(dev) && reports(dev) === w.to) return count('end: a record, the new package runs');
  if (runs(dev) === w.old) return count('end: a record, the old package runs');
  count(
    live === runs(dev)
      ? 'end: a record, another package runs'
      : 'end: a record, a package runs that is not on the card',
  );
}

/** A second run of the same step changes nothing. */
async function settles(w: World, job: Job) {
  const card = () => JSON.stringify([[...w.dev.card.keys()].toSorted().map((p) => [p, hashAt(w.dev, p)]), runs(w.dev)]);
  await run(w, job);
  await run(w, job);
  const before = card();
  await run(w, job);
  if (card() !== before) w.broken.push('repeat: the same step again does not end in one state');
}

/**
 * The first broken invariant of a sequence and the changes that step `at` made. Whether the device is `usable` is asked after the last step, or
 * after `everyStep`: the shorter sequences are all run on their own.
 */
async function check(hashlessA: boolean, steps: readonly Step[], everyStep: boolean, at = -1) {
  const w = world(hashlessA);
  let made = 0;
  for (const [i, step] of steps.entries()) {
    if (step.job) {
      const changes = await run(w, step.job, step.cut);
      if (i === at) made = changes.made;
    } else {
      step.act!(w);
      count(step.name);
    }
    if (everyStep || i === steps.length - 1) await usable(w);
    if (w.broken.length) return { why: w.broken[0], made };
  }
  ending(w);
  const last = steps.at(-1)!.job;
  if (last) await settles(w, last);
  return { why: w.broken[0], made };
}

const nameOf = (s: Step) => (s.cut ? `${s.name}, ${s.cut.how} at change ${s.cut.n}` : s.name);

/** The shortest failing sequence for each kind of failure. */
function shortest() {
  const found = new Map<string, string[]>();
  return {
    async try(hashlessA: boolean, steps: readonly Step[], everyStep = false, at = -1) {
      const { why, made } = await check(hashlessA, steps, everyStep, at);
      if (!why || found.get(why)?.length === 1) return made;
      let least = [...steps];
      for (let i = 0; i < least.length;) {
        const fewer = least.toSpliced(i, 1);
        if (fewer.length && (await check(hashlessA, fewer, true)).why === why) least = fewer;
        else i++;
      }
      const held = found.get(why);
      if (!held || least.length + 1 < held.length)
        found.set(why, [
          hashlessA ? '(a package without a hash runs first)' : '(a package with a hash runs first)',
          ...least.map(nameOf),
        ]);
      return made;
    },
    report: () => [...found].map(([why, steps]) => `${why}\n    ${steps.join('\n    ')}`).toSorted(),
  };
}

function random(seed: number) {
  let x = seed;
  return (n: number) => {
    x = (Math.imul(x, 1664525) + 1013904223) >>> 0;
    return (x >>> 8) % n;
  };
}

const RANDOM = 1500;
const HOWS: How[] = ['stopped', 'busy'];

test('every short sequence and many long ones end as they should and keep the invariants', async () => {
  const failures = shortest();
  let sequences = 0;
  let cuts = 0;
  const go = (hashlessA: boolean, steps: Step[], everyStep?: boolean, at?: number) => {
    sequences++;
    return failures.try(hashlessA, steps, everyStep, at);
  };
  /** The run at `at`, whole, and then stopped or answered busy at every change that the whole run made. */
  const everyCut = async (hashlessA: boolean, steps: Step[], at: number, hows = HOWS) => {
    const made = await go(hashlessA, steps, false, at);
    for (const how of hows)
      for (let n = 1; n <= made; n++) {
        cuts++;
        await go(hashlessA, steps.with(at, { ...steps[at]!, cut: { how, n } }));
      }
  };
  for (const hashlessA of [true, false]) {
    for (const a of BASE) await go(hashlessA, [a]);
    for (const a of BASE) for (const b of BASE) await go(hashlessA, [a, b]);
    for (const a of RUNS) await everyCut(hashlessA, [a], 0);
    for (const a of BASE) for (const b of RUNS) await everyCut(hashlessA, [a, b], 1);
    for (const a of RUNS) for (const b of BASE) await everyCut(hashlessA, [a, b], 0);
  }
  // the first update of a device today, three steps deep
  for (const a of BASE) for (const b of BASE) for (const c of RUNS) await go(true, [a, b, c]);
  for (const a of RUNS) for (const b of BASE) for (const c of RUNS) await everyCut(true, [a, b, c], 0, ['stopped']);
  const pick = random(1);
  for (let i = 0; i < RANDOM; i++) {
    const steps = Array.from({ length: 4 + pick(4) }, () => {
      const step = BASE[pick(BASE.length)]!;
      return step.job && !pick(3) ? { ...step, cut: { how: HOWS[pick(2)]!, n: 1 + pick(18) } } : step;
    });
    await go(i % 2 === 0, steps, true);
  }
  const must = [
    ...JOBS.flatMap((j) => [`run: ${j.name}`, `stopped: ${j.name}`, `busy: ${j.name}`]),
    ...EVENTS.map((e) => e.name),
    ...['no record', 'a file saved', 'a record, the new package runs', 'a record, the old package runs'].map(
      (s) => `end: ${s}`,
    ),
    ...['the device hangs', 'nothing runs', 'another package runs', 'a package runs that is not on the card'].map(
      (s) => `end: a record, ${s}`,
    ),
  ];
  console.log(
    `${sequences} sequences, ${cuts} of them with a stop or a busy answer\n${must.map((m) => `${seen.get(m) ?? 0}  ${m}`).join('\n')}`,
  );
  expect(failures.report()).toEqual([]);
  expect(must.filter((m) => !seen.get(m))).toEqual([]);
}, 120_000);
