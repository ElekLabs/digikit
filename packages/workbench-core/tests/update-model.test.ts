// A model of the update without a flash: every short sequence of what a user, a Workbench, another Workbench and the device can do, with a stop or a
// busy answer at every change of each run, and seeded longer ones, on a fake card. Every step has to end as it should: a run that nothing disturbed
// succeeds, a disturbed one fails only in a way that its disturbance explains. The invariants of docs/design/update-without-flash.md are checked
// after each. A failure is printed as short as found.
import { DkError } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { packageOffer } from '../src/firmware/package-offer.ts';
import { removeOldFiles } from '../src/firmware/package-remove.ts';
import { restorePackage } from '../src/firmware/package-restore.ts';
import { readUpdatePhase } from '../src/card/kept-update.ts';
import { PackageNotStartedError, updatePackage, type PackageUpdateResult } from '../src/firmware/package-update.ts';
import { SYSTEM_PACKAGE_PATH } from '../src/runtime/system-package.ts';
import {
  BUILD,
  brought,
  cardStep,
  FLAVOUR,
  hashOf,
  MODULE,
  moduleAt,
  MOVED_MODULE,
  moveModule,
  newDevice,
  packageOf,
  SERVICE,
  serviceOf,
  userModule,
  type Build,
  type Device,
  type Flavour,
} from './update-fake-device.ts';

const RECORD = 'digikit/update';
const OLD = ['digikit/update-old/', 'digikit/update-old-2/'];
const OLD_PACKAGES = OLD.map((folder) => `${folder}system.dksp`);
const isOld = (path: string) => OLD.some((folder) => path.startsWith(folder));
const livePath = (kept: string) =>
  OLD_PACKAGES.includes(kept) ? SYSTEM_PACKAGE_PATH : kept.slice(kept.indexOf('/', 'digikit/'.length) + 1);
/** How often the words for a package that did not start say to turn the device off and on. */
const TOLD = Number(/at most (\d+)/.exec(new PackageNotStartedError(true).message)?.[1] ?? 1);

/** How often each thing happened, over all sequences: a model that never does one of them proves nothing about it. */
const seen = new Map<string, number>();
const count = (what: string) => void seen.set(what, (seen.get(what) ?? 0) + 1);

/** The checks. Each counts how often it had something to compare: one that never did proves nothing, and the test fails. */
const CHECKS = [
  'the package that runs is not deleted',
  'a file of the user is not deleted',
  'an old file is not the only copy',
  'an old file goes only when it may',
  'a file of the user beside a kept one survives',
  'a complete mark is true',
  'a run that changed nothing kept the way back',
  'what the user deleted does not come back in silence',
  'what differs since the update is named before the way back',
  'a complete update offers the way back',
  'the way back brings a package that ran',
  'a moved module gets its old file at the new path',
] as const;
function must(w: World, checked: (typeof CHECKS)[number], ok: boolean, why: string) {
  count(`check: ${checked}`);
  if (!ok) w.broken.push(why);
}

/** The module's paths, the one of before and the one that digikit moves it to. */
const MODULES = [MODULE, MOVED_MODULE];
const moduleHash = (dev: Device) => hashAt(dev, moduleAt(dev.card));

/** The card files that a way back can touch, and their hashes. */
const cardFilesOf = (dev: Device) =>
  new Map(
    [...dev.card.keys()].filter((p) => /^(modules|services|ports)\//.test(p)).map((p) => [p, hashAt(dev, p)!] as const),
  );

interface Earlier {
  old: string;
  to?: string;
  at: string;
  held: ReadonlySet<string>;
  /** The files of the user that were not lost when the newer update began. */
  mine: ReadonlySet<string>;
  /** Its old files by path: all of them are there for its way back. */
  files: ReadonlyMap<string, string>;
  left?: Map<string, string>;
  deleted: ReadonlySet<string>;
}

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
  /**
   * The update that `old` belongs to is complete, as the design says it: its package ran with every module. 'maybe': it did in a run that was cut,
   * so its mark may or may not be written.
   */
  complete: boolean | 'maybe';
  /** The card files as the complete update left them. */
  left?: Map<string, string>;
  /** What the user deleted after it, while no way back had begun. */
  deleted: Set<string>;
  /** A way back was accepted and cut: what differs now is its own doing. */
  backBegun: boolean;
  /** The complete update that the last one took the place of, while its old package is where it was. `held`: what it keeps as old. */
  prev?: Earlier;
  /** `prev` as the running way back found it: set while the newer update is open and the one before is still kept. */
  prevWas?: Earlier;
  /** The old files of a complete update that a later one took the place of: they may go once the new files are on the card. */
  stale: Set<string>;
  /** `stale` may go at any time: their package is gone, or a removal began while the new files were there and was cut. */
  dropping: boolean;
  /** What the old one needs: the files that were on the card as its update began, and those of the user that it replaced. */
  needed: Set<string>;
  /** As the run began there was no old package to go back to, or the update brought it again: old files are not needed. */
  noWayBack: boolean;
  /** Files of the user and of another Workbench, put on the card while an update is open: never lost. */
  mine: Set<string>;
  /** Card files that the user removed and did not bring back. */
  removed: Set<string>;
  /** digikit moved the module after the complete update, and the user has not touched it since. */
  moved: boolean;
  /** Files of the user that the card step met where one is kept already. */
  beside: Set<string>;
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
    complete: false,
    deleted: new Set(),
    backBegun: false,
    stale: new Set(),
    dropping: false,
    needed: new Set(),
    noWayBack: false,
    mine: new Set(),
    moved: false,
    beside: new Set(),
    removed: new Set(),
    users: 0,
    confirming: false,
    broken: [],
  };
  w.dev.onLost((hash, path, by) => {
    // the file of the package that runs is replaced only by the next package: written over it, or swapped into its place
    if (hash === runs(w.dev))
      must(
        w,
        'the package that runs is not deleted',
        by !== 'delete' || path === SYSTEM_PACKAGE_PATH,
        'C: the package that runs is deleted',
      );
    if (w.mine.size)
      must(
        w,
        'a file of the user is not deleted',
        !w.mine.has(hash) || hash === w.stranger,
        'A: a file that the update did not bring is deleted',
      );
    const earlier = w.confirming && givesWay(w);
    if (earlier) restore(w, earlier);
    if (!w.held.has(hash)) return;
    if (isOld(path))
      must(
        w,
        'an old file is not the only copy',
        w.dev.card.has(livePath(path)),
        'A: the only copy of a file is deleted and nothing takes its place',
      );
    // The old files of the complete update before are needed while its new package is live and the newer update has kept nothing; they go only
    // once the newer package is live with its card files, the old package first: while that one is there, all its files are.
    const isPackage = OLD_PACKAGES.includes(path);
    const packageStays =
      !isPackage && isOld(path) && w.dev.card.has(`${path.slice(0, path.indexOf('/', 'digikit/'.length))}/system.dksp`);
    const stale = w.stale.has(hash) && !packageStays && (w.dropping || newThere(w));
    if (stale) w.dropping = true;
    must(
      w,
      'an old file goes only when it may',
      // by the user; by the next update; or when there is nothing to go back to
      !packageStays && (w.confirming ? keptRuns(w) : stale || (w.noWayBack && newRuns(w) && w.dev.loads())),
      'C: an old file is deleted although the way back still needs it',
    );
  });
  return w;
}

/** A new package runs: only a reported hash says so. */
const newRuns = (w: World) => w.brought.has(reports(w.dev) ?? '');

/** What the user may keep: another package than the old one, which says which it is. */
const keptRuns = ({ dev, old, to }: World) => !!reports(dev) && (to === old || reports(dev) !== old);

const packageAt = ({ dev }: World, hash: string | undefined) =>
  !!hash && [SYSTEM_PACKAGE_PATH, ...OLD_PACKAGES].some((p) => hashAt(dev, p) === hash);
const oldOnCard = (w: World) => packageAt(w, w.old);

/** The new package is live, not only staged, and the card files of its build are on the card. */
const newThere = (w: World) => {
  const bytes = w.dev.card.get(SYSTEM_PACKAGE_PATH);
  if (!bytes || hashOf(bytes) !== w.to) return false;
  // the card step brings no service where the user removed it
  const service = hashAt(w.dev, SERVICE);
  return bytes[0] === BUILD.P || (service ? service === hashOf(serviceOf(bytes[0] as Build)) : w.removed.has(SERVICE));
};

/** What the record says: which state the update is in, which folder it keeps in and which package it names as the old one. */
const record = ({ dev }: World) => {
  // the record under another name: of before, or of a way back that has begun
  const bytes = dev.card.get(RECORD) ?? dev.card.get(`${RECORD}-back`) ?? dev.card.get(`${RECORD}-before`);
  if (!bytes) return undefined;
  return JSON.parse(new TextDecoder().decode(bytes)) as {
    to: string;
    complete?: true;
    second?: true;
    files: Record<string, { old?: string }>;
  };
};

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
  const kept = [SYSTEM_PACKAGE_PATH, ...OLD_PACKAGES].map((p) => hashAt(w.dev, p));
  if (oldOnCard(w) || (w.stranger && kept.includes(w.stranger))) return;
  noteStranger(w);
  const live = hashAt(w.dev, SYSTEM_PACKAGE_PATH);
  if (!live || runs(w.dev) !== live) return;
  w.old = live;
  w.held.add(live);
  w.mine.delete(live);
}

const cardFiles = ({ dev }: World) =>
  new Set([...dev.card.keys()].filter((p) => !p.startsWith('digikit/')).map((p) => hashAt(dev, p)!));

/** A new update, which has nothing of an earlier one to keep. */
function fresh(w: World) {
  w.dropping = false;
  w.brought = new Set();
  w.old = runs(w.dev);
  w.stranger = undefined;
  noteStranger(w);
  w.held = cardFiles(w);
  if (w.old && hashAt(w.dev, SYSTEM_PACKAGE_PATH) === w.old) {
    w.held.add(w.old);
    w.mine.delete(w.old);
  }
  w.needed = new Set(w.held);
}

/**
 * What an update to `brings` begins with. Over a complete update it keeps what runs as the old one, but only from its first change of the card: the
 * returned function puts the expectation back when the run changed nothing of it.
 */
function begin(w: World, brings: string): (() => unknown) | undefined {
  const held = record(w);
  // the new package ran with its modules: also when the user has deleted one since, which an open update puts back first
  const kept = (path: string) => w.dev.card.has(path) || OLD.some((folder) => w.dev.card.has(`${folder}${path}`));
  const ran = reports(w.dev) === w.to && hashAt(w.dev, SYSTEM_PACKAGE_PATH) === w.to && !w.dev.state.safe;
  const holds = ran && w.dev.running()![1] !== FLAVOUR.refuses && kept(SERVICE) && MODULES.some(kept);
  // after a cut run that may or may not have written the mark, either is right: only here the record says which
  // a cut way back may or may not have marked its begin: either is right, and the record's name says which
  const done =
    w.backBegun && !tookNoStep(w)
      ? held?.complete === true && !w.dev.card.has(`${RECORD}-back`)
      : w.complete === true || holds || (w.complete === 'maybe' && held?.complete === true);
  if (!held) {
    w.stale = new Set();
    fresh(w);
    w.mine = new Set();
    w.complete = false;
    w.left = undefined;
    w.prev = undefined;
    w.deleted = new Set();
    w.backBegun = false;
    return;
  }
  const running = runs(w.dev);
  // the running package cannot be kept, or it is the one that is brought: the old one stays
  if (!done || !reports(w.dev) || running === brings || hashAt(w.dev, SYSTEM_PACKAGE_PATH) !== running) {
    // a later update than the complete one, or than the one to another package, leaves its own card files
    const later = !!w.complete || w.to !== brings;
    adopt(w);
    // an update over a complete one that cannot keep what runs may have opened it again
    return () => {
      if (!w.dev.changes().made) return;
      if (later) w.left = undefined;
      if (w.complete) w.complete = 'maybe';
    };
  }
  const { old, to, stranger, stale: earlier } = w;
  const { left, prev, deleted } = w;
  const before = {
    old,
    to,
    brought: w.brought,
    stranger,
    stale: earlier,
    held: new Set(w.held),
    complete: true as const,
  };
  const kept_ = { left, prev, deleted: new Set(deleted) };
  const at = OLD_PACKAGES.find((p) => !!old && hashAt(w.dev, p) === old);
  const files = () => JSON.stringify([hashAt(w.dev, SYSTEM_PACKAGE_PATH), [...cardFilesOf(w.dev)].toSorted()]);
  const was = files();
  const mine = new Set(w.mine);
  const kept_files = new Map(
    at
      ? [...w.dev.card.keys()]
          .filter((p) => p.startsWith(at.slice(0, -'system.dksp'.length)))
          .map((p) => [p, hashAt(w.dev, p)!] as const)
      : [],
  );
  w.stale = new Set([...w.dev.card.keys()].filter(isOld).map((p) => hashAt(w.dev, p)!));
  const stale = w.stale;
  fresh(w);
  // with its package gone there is nothing to go back to
  w.dropping = !at;
  w.held = new Set([...w.held, ...stale]);
  w.complete = false;
  w.prev =
    old && at ? { old, to, at, held: before.held, mine, files: kept_files, left, deleted: kept_.deleted } : undefined;
  return () => {
    if (files() !== was) {
      w.backBegun = false;
      w.left = undefined;
      return void count('an update after a complete one');
    }
    if (at)
      must(
        w,
        'a run that changed nothing kept the way back',
        packageAt(w, old),
        'C: nothing was changed and the way back is gone',
      );
    Object.assign(w, before, kept_);
  };
}

const tookNoStep = (w: World) =>
  hashAt(w.dev, SYSTEM_PACKAGE_PATH) === w.to && hashAt(w.dev, 'digikit/update-new/system.dksp') !== w.to;

/** A change by the user or another Workbench: what it destroys is theirs to destroy. */
function theirs(w: World, path: string, bytes: Uint8Array | undefined) {
  if (MODULES.includes(path)) w.moved = false;
  const before = hashAt(w.dev, path);
  if (bytes) w.dev.card.set(path, bytes);
  else w.dev.card.delete(path);
  if (bytes) w.removed.delete(path);
  else w.removed.add(path);
  if (bytes) w.deleted.delete(path);
  // a way back takes the package first: while the new one is still in its place and was never moved aside, it has done nothing
  else if (before && w.complete === true && (!w.backBegun || tookNoStep(w))) w.deleted.add(path);
  if (before && ![...w.dev.card.keys()].some((p) => hashAt(w.dev, p) === before)) {
    w.held.delete(before);
    w.mine.delete(before);
  }
  // a second copy of an old file is that file
  if (bytes && !!record(w) && !w.held.has(hashOf(bytes))) w.mine.add(hashOf(bytes));
}

/**
 * The complete update that a newer one was to take the place of is the state again: its old files are the old ones, the files that it brought
 * are not, and what the user changed since it ended stays a change.
 */
function restore(w: World, prev: Earlier) {
  w.old = prev.old;
  w.to = prev.to;
  w.brought = new Set([prev.to!]);
  w.held = new Set(prev.held);
  // a file of the user that the cut update had taken is the user's again
  w.mine = new Set([...w.mine, ...prev.mine]);
  w.stale = new Set();
  w.complete = true;
  w.left = prev.left && new Map(prev.left);
  w.deleted = new Set(prev.deleted);
  w.prev = undefined;
}

/** A newer update whose kept files went back has changed nothing, and the next step takes it away: the complete one is the state again. */
function givesWay(w: World): Earlier | undefined {
  const held = record(w);
  const prev = w.prev;
  const stands = prev && held?.complete && held.to === prev.to && hashAt(w.dev, prev.at) === prev.old;
  return stands ? prev : undefined;
}

/** A run of the Workbench under test. */
interface Job {
  name: string;
  brings?: Uint8Array;
  run(w: World): Promise<{ lines: string[]; changed?: boolean }>;
  /** What the run named to the user before it changed anything. */
  named?: string[];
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
    // where one is kept already, in the folder of this update, the user's file must stay on the card
    if (hash && w.dev.card.has(`${OLD[record(w)?.second ? 1 : 0]}${path}`)) {
      if (w.mine.has(hash)) w.beside.add(hash);
      continue;
    }
    if (!hash || !w.mine.delete(hash)) continue;
    w.held.add(hash);
    w.needed.add(hash);
  }
};

/** The way back of a user who says yes, and what was named to them first. */
function back(dev: Device) {
  const named: string[] = [];
  const done = restorePackage({
    session: dev.session,
    check: () => {},
    proceed: async (warnings) => !!named.push(...warnings),
  });
  return { done, named };
}

/** What a way back has to name before it changes anything, from the card as it is now. */
function differs(w: World, dev: Device) {
  if (w.complete !== true || w.backBegun || !w.left) return [];
  const now = cardFilesOf(dev);
  return [...new Set([...w.left.keys(), ...now.keys()])].filter((p) => w.left!.get(p) !== now.get(p));
}

/** After a way back: every difference was named, and nothing that the user deleted came back in silence. */
function judgeBack(w: World, dev: Device, paths: readonly string[], named: readonly string[]) {
  for (const path of paths)
    must(
      w,
      'what differs since the update is named before the way back',
      named.some((line) => line.includes(path)),
      `G: the way back does not name ${path.split('/')[0]}`,
    );
}

/** After a way back that put the old module back: at the place that digikit moved it to, and at no other. */
function judgeMoved(w: World, dev: Device, out: { lines: string[] }) {
  const old = OLD.map((folder) => `${folder}${MOVED_MODULE}`);
  if (!w.moved || out.lines.some((l) => l.startsWith('Not put back'))) return;
  const renamed = dev.steps.find(
    (s) => s.startsWith('rename digikit/update-old') && MODULES.some((p) => s.endsWith(` ${p}`)),
  );
  if (!renamed) return;
  must(
    w,
    'a moved module gets its old file at the new path',
    renamed.endsWith(` ${MOVED_MODULE}`) && !dev.card.has(MODULE) && !old.some((p) => dev.card.has(p)),
    'I: the old file of a moved module is not at its new path',
  );
}

/** A path that the user emptied and a run filled from the old files. */
function judgeDeleted(w: World, dev: Device, named: readonly string[]) {
  for (const path of w.deleted) {
    const returned = dev.steps.some((s) => s.startsWith('rename digikit/update-old') && s.endsWith(` ${path}`));
    must(
      w,
      'what the user deleted does not come back in silence',
      !returned || (!path.startsWith('modules/') && named.some((line) => line.includes(path))),
      `H: a deleted file of ${path.split('/')[0]} comes back in silence`,
    );
  }
}

const update = (w: World, bytes: Uint8Array): Promise<PackageUpdateResult> => {
  const pkg = brought(bytes);
  return updatePackage({
    session: w.dev.session,
    pkg,
    check: () => {},
    updateCardFiles: (replacing) =>
      cardStep(
        w.dev,
        pkg,
      )(async (paths) => {
        taken(w)(paths);
        await replacing(paths);
      }),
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
      if (!w.dev.loads()) return undefined;
      const held = record(w);
      if (held && !held.complete && w.dev.state.free > 1000)
        return 'an update ran with its modules and is not complete';
      if (!held && leftOver(w.dev)) return 'an update ended with old files and no record';
      if (w.old !== hashOf(brings) && oldOnCard(w) && !held) return 'a complete update did not keep the old package';
      return undefined;
    },
  };
};

const says = (error: unknown, words: string) => error instanceof Error && error.message.includes(words);

const backJob: Job = {
  name: 'way back',
  run(w) {
    const way = back(w.dev);
    this.named = way.named;
    return way.done;
  },
  refuses: (w, e) => says(e, 'no old system package') && !(!!record(w) && w.old !== w.to && oldOnCard(w)),
  wrong(w, out) {
    if (out.lines.some((l) => l.startsWith('Not put back'))) return undefined;
    if (w.old && runs(w.dev) !== w.old && runs(w.dev) !== w.stranger) return 'a way back ended without the old package';
    const prev = w.prevWas;
    const held = record(w);
    if (!prev) return held || leftOver(w.dev) ? 'a way back ended with something left' : undefined;
    // the complete update that the one taken back had taken the place of is the state again
    if (!held || [...prev.files].some(([p, hash]) => hashAt(w.dev, p) !== hash))
      return 'a way back lost the complete update before it';
    count('a way back to a complete update');
    restore(w, prev);
    return undefined;
  },
};

/** Another package than the old one runs from the card and says so: the user can keep it. */
const canKeep = (w: World) =>
  !!record(w) &&
  !!reports(w.dev) &&
  reports(w.dev) !== w.old &&
  reports(w.dev) !== w.stranger &&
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
  refuses: (w, e) => (says(e, 'no old files') && !record(w)) || (says(e, 'old files are kept') && !canKeep(w)),
  wrong: (w) => (!!record(w) || leftOver(w.dev) ? 'a removal ended with old files left' : undefined),
};

/** A release of digikit moves the module. Install and the card step refuse that while an update is open. */
const moveJob: Job = {
  name: 'digikit moves a module',
  async run(w) {
    if ((await readUpdatePhase(w.dev.session, await w.dev.session.info())) === 'open') return { lines: [] };
    await moveModule(w.dev);
    return { lines: [] };
  },
  refuses: () => false,
  wrong: () => undefined,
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
  moduleHash(dev) === hashOf(Uint8Array.of(20 + bytes[0]!));

/** One run; returns how many changes it made and whether its stop happened. */
async function run(w: World, job: Job, cut?: Step['cut']) {
  const { dev } = w;
  const before = { hung: dev.state.hung, full: dev.state.free < 1000 };
  dev.stopAfter(0);
  if (cut?.how === 'stopped') dev.stopAfter(cut.n);
  if (cut?.how === 'busy') dev.busyAt(cut.n);
  let settle: (() => unknown) | undefined;
  if (job.brings) {
    settle = begin(w, hashOf(job.brings));
    w.to = hashOf(job.brings);
    w.brought.add(w.to);
    w.noWayBack = w.to === w.old || !oldOnCard(w);
  }
  count(`run: ${job.name}`);
  if (job.brings) w.moved = false;
  const isBack = job.name === backJob.name;
  const paths = isBack ? differs(w, dev) : [];
  w.prevWas = isBack && !w.complete && w.prev && hashAt(dev, w.prev.at) === w.prev.old ? w.prev : undefined;
  let out: Awaited<ReturnType<Job['run']>> | undefined;
  let error: unknown;
  try {
    out = await job.run(w);
  } catch (e) {
    error = e;
  }
  const changes = dev.changes();
  settle?.();
  const earlier = job.brings && givesWay(w);
  if (earlier) {
    count('an update that gives way to the complete one');
    restore(w, earlier);
  }
  const record_ = record(w);
  if (
    job.name === moveJob.name &&
    w.complete === true &&
    record_?.complete &&
    dev.steps.some((s) => s.endsWith(` ${MOVED_MODULE}`))
  )
    w.moved = true;
  // the old files of the update before are gone: nothing of them is needed any more
  if (w.stale.size && !dev.card.has(`${RECORD}-before`)) {
    for (const hash of w.stale) if (!w.needed.has(hash)) w.held.delete(hash);
    w.stale = new Set();
  }
  judgeDeleted(w, dev, job.named ?? []);
  if (isBack && out) judgeMoved(w, dev, out);
  if (out || job.named?.length) judgeBack(w, dev, paths, job.named ?? []);
  if (isBack && changes.hit && changes.made) w.backBegun = true;
  if (job.brings) {
    // complete as the design says it, seen from outside: the new package runs from the card with its modules, and there is an old one
    const holds = reports(dev) === w.to && hashAt(dev, SYSTEM_PACKAGE_PATH) === w.to && dev.loads() && w.old !== w.to;
    // what a later card step writes is the update's, not a change since
    for (const step of dev.steps) {
      const path = /^put ((?:modules|services|ports)\/\S+)$/.exec(step)?.[1];
      if (path && w.left && dev.card.has(path)) w.left.set(path, hashAt(dev, path)!);
    }
    if (holds && out && !changes.hit && !before.full) {
      w.left ??= cardFilesOf(dev);
      w.complete = true;
    } else if (holds && !w.complete) w.complete = 'maybe';
  }
  if (!record(w)) {
    w.complete = false;
    w.deleted = new Set();
    w.backBegun = false;
  }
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
    if (!record(w) && leftOver(dev)) w.broken.push('something of an update is left with no record');
  }
  const held = record(w);
  if (held?.complete)
    must(w, 'a complete mark is true', !!w.complete, 'C: an update is marked complete although it never was');
  for (const hash of w.beside)
    must(
      w,
      'a file of the user beside a kept one survives',
      [...dev.card.keys()].some((p) => hashAt(dev, p) === hash),
      'A: a file of the user beside a kept one is gone',
    );
  w.beside = new Set();
  // B: after a run that resolved, and after the next one that nothing disturbs, whatever it answers. A file that the way back names as not put
  // back waits for the run after.
  const left = out?.lines.some((l) => l.startsWith('Not put back'));
  // a way back that refuses writes nothing, so what an update left stays for the next step
  // digikit's move is no step of the update, and puts nothing back
  const refused = (!out && isBack) || job.name === moveJob.name;
  if ((out || (!changes.hit && !before.hung)) && !refused && !left && held && !held.complete)
    for (const path of dev.card.keys())
      if (path.startsWith(OLD[held.second ? 1 : 0]!) && !dev.card.has(livePath(path)))
        w.broken.push(`B: a kept file was left away from its empty place (${livePath(path)})`);
  // the update is over: what it held is no longer old
  if (!record({ ...w, dev })) w.held.clear();
  dev.stopAfter(0);
  return changes;
}

const toB = updateJob('update to B', BUILD.B);
const JOBS: Job[] = [
  toB,
  updateJob('update to C', BUILD.C),
  updateJob('update that changes no card file', BUILD.P),
  updateJob('update to B that does not start', BUILD.B, FLAVOUR.noStart),
  updateJob('update to B that hangs', BUILD.B, FLAVOUR.hangs),
  updateJob('update to B that refuses a service', BUILD.B, FLAVOUR.refuses),
  backJob,
  removeJob,
  moveJob,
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
  {
    name: 'the user installs a newer module',
    act: (w) => theirs(w, moduleAt(w.dev.card), userModule(++w.users, true)),
  },
  {
    name: 'the user installs an older module',
    act: (w) => theirs(w, moduleAt(w.dev.card), userModule(++w.users, false)),
  },
  { name: 'the user deletes the module', act: (w) => theirs(w, moduleAt(w.dev.card), undefined) },
  otherInstall('another Workbench installs O', BUILD.O, true),
  otherInstall('another Workbench installs A', BUILD.A, true),
  otherInstall('another Workbench installs an older package without a hash', BUILD.H, true),
  otherInstall('another Workbench copies O and does not restart', BUILD.O, false),
  { name: 'power cycle', act: (w) => w.dev.powerCycle() },
  { name: 'the card is full', act: (w) => (w.dev.state.free = 1) },
];
const BASE: Step[] = [...RUNS, ...EVENTS];

/** Changes of the other card files, by anyone: too many for every depth, so they are run in pairs, after a complete update and at random. */
const FILES: Step[] = [
  { name: 'a module is added', act: (w) => theirs(w, 'modules/mine.dkm', userModule(++w.users, true)) },
  { name: 'the service is replaced', act: (w) => theirs(w, SERVICE, Uint8Array.of(19, ++w.users)) },
  { name: 'the service is deleted', act: (w) => theirs(w, SERVICE, undefined) },
  { name: 'a port file is added', act: (w) => theirs(w, 'ports/x.dkport', Uint8Array.of(70, ++w.users)) },
];
const ALL: Step[] = [...BASE, ...FILES];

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
  const there = w.old !== w.to && packageAt({ ...w, dev }, w.old);
  if (w.complete === true && there)
    must(w, 'a complete update offers the way back', said.back, 'F: a complete update does not offer the way back');
  if (!dev.running()) {
    if (!said.install && !said.back) w.broken.push('E: nothing runs and nothing is offered');
    if (there && !!record({ ...w, dev }) && !said.back) w.broken.push('E: nothing runs and no way back is offered');
  } else if (said.back && !said.remove && dev.loads() && runs(dev) !== w.old && runs(dev) !== w.stranger) {
    // another package works: the user keeps it (it says which it is), or is told to install one
    const other = dev.state.running[0];
    if ((other === BUILD.O && reports(dev)) || (other === BUILD.H && !said.install))
      w.broken.push('E: another package works and the old one can only be put over it');
  }
  if (!said.back) return;
  const paths = differs(w, dev);
  const way = back(dev);
  try {
    await way.done;
  } catch (e) {
    w.broken.push(`E: the offered way back fails: ${String(e)}`);
    return;
  }
  judgeDeleted(w, dev, way.named);
  judgeMoved(w, dev, await way.done);
  judgeBack(w, dev, paths, way.named);
  const now = runs(dev);
  if (!now) w.broken.push('E: the offered way back leaves nothing running');
  else
    must(
      w,
      'the way back brings a package that ran',
      now === w.stranger || w.dev.ran.has(now),
      'D: the way back brings a package that never ran',
    );
}

function ending(w: World) {
  const { dev } = w;
  if ([...dev.card.keys()].some((p) => p.startsWith('digikit/saved'))) count('end: a file saved');
  if (!record({ ...w, dev })) return count('end: no record');
  if (record(w)!.complete) count('end: a complete update');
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
  const toBStep = RUNS.find((r) => r.name === toB.name)!;
  const moveStep = RUNS.find((r) => r.name === moveJob.name)!;
  for (const hashlessA of [true, false]) {
    for (const a of ALL) await go(hashlessA, [a]);
    for (const a of ALL) for (const b of ALL) await go(hashlessA, [a, b]);
    for (const a of RUNS) await everyCut(hashlessA, [a], 0);
    for (const a of BASE) for (const b of RUNS) await everyCut(hashlessA, [a, b], 1);
    for (const a of RUNS) for (const b of BASE) await everyCut(hashlessA, [a, b], 0);
  }
  // the first update of a device today, three steps deep
  for (const a of BASE) for (const b of BASE) for (const c of RUNS) await go(true, [a, b, c]);
  for (const a of RUNS) for (const b of BASE) for (const c of RUNS) await everyCut(true, [a, b, c], 0, ['stopped']);
  // after a complete update digikit moves the module: something happens, then a run
  for (const how of HOWS)
    for (let n = 1; n <= 3; n++)
      for (const c of ALL)
        for (const d of RUNS) {
          cuts++;
          await go(false, [toBStep, { ...moveStep, cut: { how, n } }, moveStep, c, d]);
        }
  for (const c of ALL) for (const d of RUNS) await everyCut(false, [toBStep, moveStep, c, d], 3, ['stopped']);
  // an update after a complete one is answered busy at each change, the card is then full, and a run follows: twice the way back ends on the first build
  const fullCard = EVENTS.find((e) => e.name === 'the card is full')!;
  const toC = RUNS.find((r) => r.name === 'update to C')!;
  for (const hashlessA of [true, false])
    for (const d of RUNS) await everyCut(hashlessA, [toBStep, toC, fullCard, d], 1, ['busy']);
  // after a complete update: two things happen, then a run
  for (const a of RUNS.filter((r) => r.name === 'update to B' || r.name === 'update that changes no card file'))
    for (const b of ALL) for (const c of ALL) for (const d of RUNS) await go(false, [a, b, c, d]);
  // a way back of a complete update, cut before, at and after its first step, then something happens, then a run
  for (const n of [1, 2, 3])
    for (const how of HOWS)
      for (const c of ALL)
        for (const d of RUNS) {
          cuts++;
          const backCut = { ...RUNS.find((r) => r.name === backJob.name)!, cut: { how, n } };
          await go(false, [RUNS.find((r) => r.name === toB.name)!, backCut, c, d]);
        }
  const pick = random(1);
  for (let i = 0; i < RANDOM; i++) {
    const steps = Array.from({ length: 4 + pick(4) }, (): Step => {
      const step = ALL[pick(ALL.length)]!;
      return step.job && !pick(3) ? { ...step, cut: { how: HOWS[pick(2)]!, n: 1 + pick(18) } } : step;
    });
    // a full card right after a busy answer is rare by chance: every fourth sequence has the two together
    if (!pick(4)) {
      const busy: Step = { ...RUNS[pick(RUNS.length)]!, cut: { how: 'busy', n: 1 + pick(18) } };
      steps.splice(pick(steps.length), 0, busy, fullCard);
    }
    await go(i % 2 === 0, steps, true);
  }
  const happened = [
    ...CHECKS.map((c) => `check: ${c}`),
    ...FILES.map((e) => e.name),
    ...JOBS.flatMap((j) => [`run: ${j.name}`, `stopped: ${j.name}`, `busy: ${j.name}`]),
    ...EVENTS.map((e) => e.name),
    'an update after a complete one',
    'a way back to a complete update',
    'an update that gives way to the complete one',
    ...[
      'no record',
      'a complete update',
      'a file saved',
      'a record, the new package runs',
      'a record, the old package runs',
    ].map((s) => `end: ${s}`),
    ...['the device hangs', 'nothing runs', 'another package runs', 'a package runs that is not on the card'].map(
      (s) => `end: a record, ${s}`,
    ),
  ];
  console.log(
    `${sequences} sequences, ${cuts} of them with a stop or a busy answer\n${happened.map((m) => `${seen.get(m) ?? 0}  ${m}`).join('\n')}`,
  );
  expect(failures.report()).toEqual([]);
  expect(happened.filter((m) => !seen.get(m))).toEqual([]);
}, 600_000);
