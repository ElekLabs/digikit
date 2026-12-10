// Machine-wide emulator slots: a command prefix for device and conformance targets.
//
//   node tools/devtools/emu-slot.mjs -- <command...>
//
// Every Nx launcher run has its own CPU budget, so several lanes at once can start more emulators than
// the machine runs well. This wrapper takes one of N slots shared by all worktrees of the clone
// (`<git common dir>/emu-slots/slot-<i>`), runs the command with inherited stdio, releases the slot and
// exits with the command's status (a signal n becomes 128+n). It waits without a time limit.
// N is the ceiling of tools/nx/resources.mjs (cores and RAM). A task has cores by DSP mode (DIGI_EMU_DSP, set by the Nx
// target from the runtimeAcceptance record: zero 1 core, sharc 3, device-tests.mjs taskMode). A slot is taken only when
// the cores of the running tasks plus this one fit the core budget (the performance cores, DIGI_BUDGET) and the machine has
// that many idle cores beside the reserve. Waiters are served by priority: the longest expected run first (its last
// duration, kept clone-wide beside the slots, else coupled before zero-DSP), so long coupled tasks start first and do not end the gate alone.
// One waiter at a time holds the `admit` lock and decides, in serving order (selectAdmission): the first waiter whose needs
// fit (core budget, then its idle check) is admitted, and one that does not fit never blocks those behind it. The 1 s CPU
// sample is taken once per round, outside the lock, and shared through `idle.json`. The first emulator is always admitted.
// A waiter that fails to get the lock keeps its last real decision in its ticket (status shows why it waits).
// After an admission the lock is kept for RAMP_MS, so the next decision sees the load of the new emulator.
// The lane that holds the merge slot (`<git common dir>/merge-slot.json`, its `branch`) goes first among the waiters: a
// ticket whose lane branch matches ranks above every priority. A run (DIGI_RUN_DIR, one Nx launcher run) with no emulator
// yet also ranks above the rest and is admitted at once past the idle check (not the core budget), so a run is never starved.
// DIGI_EMU_SLOTS=N is a fixed count with no core, idle or order check (for an A/B).
//
// Lock rules are those of tests/regression/runtime/run-claim.ts: the lock file appears with the pid in it
// (written aside, then linked into place). A dead pid is taken over by renaming the lock away first. An
// unreadable lock counts as held until it is 10 minutes old. The admit lock is stale after ADMIT_MAX_MS even with a
// live pid. Release removes the lock only if it holds our pid.
import { spawn, spawnSync } from 'node:child_process';
import { constants } from 'node:os';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { needsBenchlock, underBenchlock } from '../nx/bench-lock.mjs';
import { retryDecision } from '../nx/retry.mjs';
import { MODE_CORES, RAMP_MS, budget, idleCores, reserve, workCores } from '../nx/resources.mjs';

// Version of the ticket and holder files and of the admission rules. Bump it with any change a second copy of this file
// would misread, and with any change to the admission rules. Every ticket and holder file carries it.
export const PROTOCOL_VERSION = 2;

const UNREADABLE_LOCK_MS = 10 * 60_000;
const POLL_MS = 500; // the default; a task may set its own `pollMs`
const MAX_TAIL = 2_000_000;

const alive = (pid) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error.code !== 'ESRCH';
  }
};

const lockText = (lock) => {
  try {
    return fs.readFileSync(lock, 'utf8');
  } catch {
    return undefined;
  }
};

// The admit lock is held for one decision plus RAMP_MS. Older than this, it is stale even if its pid lives:
// a holder that never releases it would otherwise block every waiter of the machine.
export const ADMIT_MAX_MS = 30_000;

const ageMs = (lock) => {
  try {
    return Date.now() - fs.statSync(lock).mtimeMs;
  } catch {
    return 0;
  }
};

// Whether the lock names a live process, or is too new to judge. A missing lock is not held. With `maxAgeMs`,
// a lock older than that is not held, whatever its pid.
const held = (lock, maxAgeMs) => {
  const text = lockText(lock);
  if (text === undefined) return false;
  if (maxAgeMs !== undefined && ageMs(lock) > maxAgeMs) return false;
  const pid = Number.parseInt(text, 10);
  if (Number.isInteger(pid) && pid > 0) return alive(pid);
  try {
    return Date.now() - fs.statSync(lock).mtimeMs < UNREADABLE_LOCK_MS;
  } catch {
    return false;
  }
};

let staleCount = 0;

export const tryLock = (lock, maxAgeMs) => {
  const tmp = `${lock}.${process.pid}.tmp`;
  fs.writeFileSync(tmp, String(process.pid));
  try {
    for (let attempt = 0; attempt < 3; attempt++) {
      try {
        fs.linkSync(tmp, lock);
        return true;
      } catch (error) {
        if (error.code !== 'EEXIST') throw error;
      }
      if (held(lock, maxAgeMs)) return false;
      const seen = lockText(lock);
      const away = `${lock}.stale-${process.pid}-${++staleCount}`;
      try {
        fs.renameSync(lock, away);
      } catch {
        continue; // another process removed it first: try the link again
      }
      if (lockText(away) !== seen) {
        // We moved a live lock that was taken meanwhile: give it back.
        try {
          fs.linkSync(away, lock);
        } catch {
          /* taken again; the owner is not harmed */
        }
        fs.rmSync(away, { force: true });
        return false;
      }
      fs.rmSync(away, { force: true });
    }
    return false;
  } finally {
    fs.rmSync(tmp, { force: true });
  }
};

export const slotCount = (env = process.env) => {
  const set = env.DIGI_EMU_SLOTS;
  if (set !== undefined && set !== '') {
    const n = Number(set);
    if (!Number.isInteger(n) || n < 1) throw new Error(`DIGI_EMU_SLOTS must be a positive integer, got ${set}`);
    return n;
  }
  return budget(workCores(), env.DIGI_BUDGET).tasks;
};

// A fixed DIGI_EMU_SLOTS has no idle check.
const liveCheck = (env = process.env) => env.DIGI_EMU_SLOTS === undefined || env.DIGI_EMU_SLOTS === '';

const slotDir = () => {
  if (process.env.DIGI_EMU_SLOT_DIR) return path.resolve(process.env.DIGI_EMU_SLOT_DIR); // tests use their own
  const done = spawnSync('git', ['rev-parse', '--git-common-dir'], { encoding: 'utf8' });
  if (done.status !== 0) throw new Error('emu-slot: not in a git checkout');
  return path.join(path.resolve(done.stdout.trim()), 'emu-slots');
};

// The worktree root of this process: the lane the task belongs to.
const laneRoot = () => {
  const done = spawnSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' });
  return done.status === 0 ? done.stdout.trim() : process.cwd();
};

// The branch names of a lane: its local branch and its upstream without the remote prefix (a `lane/NAME` branch may push elsewhere).
export const laneBranches = (lane) => {
  const git = (ref) => {
    const done = spawnSync('git', ['-C', lane, 'rev-parse', '--abbrev-ref', ref], { encoding: 'utf8' });
    return done.status === 0 ? done.stdout.trim() : '';
  };
  const upstream = git('HEAD@{upstream}').replace(/^[^/]+\//, '');
  return [git('HEAD'), upstream].filter((name) => name !== '');
};

// The branch of the merge-slot holder (`merge-slot.json` beside the slot directory), or undefined when the slot is free or unknown.
export const mergeHolderBranch = (dir) => {
  try {
    const slot = JSON.parse(fs.readFileSync(path.join(path.dirname(dir), 'merge-slot.json'), 'utf8'));
    return slot.holder !== null && typeof slot.branch === 'string' && slot.branch !== '' ? slot.branch : undefined;
  } catch {
    return undefined;
  }
};

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const slotsInUse = (dir, slots) => {
  let used = 0;
  for (let i = 0; i < slots; i++) if (held(path.join(dir, `slot-${i}`))) used++;
  return used;
};

// Cores of the task (env: DIGI_EMU_DSP, DIGI_EMU_RUNS). A task that starts several emulator processes at once (the
// fx tier runs, one coupled-run per DIGI_JOBS shard) says how many in DIGI_EMU_RUNS: it has that many times the cores of its mode.
export const taskMode = (env = process.env) => {
  const mode = env.DIGI_EMU_DSP || 'zero';
  if (!(mode in MODE_CORES)) throw new Error(`DIGI_EMU_DSP must be zero or sharc, got ${mode}`);
  return mode;
};

export const taskCores = (env = process.env) => {
  const mode = taskMode(env);
  const runs = env.DIGI_EMU_RUNS === undefined || env.DIGI_EMU_RUNS === '' ? 1 : Number(env.DIGI_EMU_RUNS);
  if (!Number.isInteger(runs) || runs < 1)
    throw new Error(`DIGI_EMU_RUNS must be a positive integer, got ${env.DIGI_EMU_RUNS}`);
  return Math.min(MODE_CORES[mode] * runs, coreCapacity(env));
};

// Core budget of the machine for emulators: the budget B of tools/nx/resources.mjs (performance cores, or DIGI_BUDGET).
export const coreCapacity = (env = process.env) => budget(workCores(), env.DIGI_BUDGET).budget;

// Expected run seconds of a task when no earlier run is recorded: a coupled run is the long one.
const GUESS_SECONDS = { zero: 120, sharc: 600 };
// A waiter that does not fit may be overtaken by smaller ones at most this many times, so a coupled head is not starved.
export const MAX_OVERTAKE = 8;

// Seconds of the last passed run of each target, one file per target in `<slot dir>/durations/`: clone-wide, like the slots.
const durationFile = (dir, target) => path.join(dir, 'durations', target.replace(/[^\w.-]/g, '_'));
export const lastRunSeconds = (dir, target) => {
  const seconds = Number(lockText(durationFile(dir, target)));
  return seconds > 0 ? seconds : undefined;
};
export const recordRunSeconds = (dir, target, seconds) => {
  try {
    const file = durationFile(dir, target);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(`${file}.${process.pid}.tmp`, String(seconds));
    fs.renameSync(`${file}.${process.pid}.tmp`, file);
  } catch {
    /* an order hint is advice and never fails a task */
  }
};

// Measured cores of a target: the p90 of its process tree's CPU over a passed run that was admitted with idle headroom
// (a run admitted into contention measures the contention, which would lower the next charge and admit more of it). One
// file per target, DSP mode and DIGI_EMU_RUNS in `<slot dir>/cores/`, holding the p90 of the last RECORDED_RUNS such runs.
// The charge is the largest of them (at least half the declared charge, at least 1, at most the declared charge).
const RECORDED_RUNS = 5;
export const coresKey = (target, mode, runs) => `${target}|${mode}|${runs}`;
const coresFile = (dir, key) => path.join(dir, 'cores', key.replace(/[^\w.-]/g, '_'));
export const lastRunCores = (dir, key) => {
  try {
    const list = JSON.parse(lockText(coresFile(dir, key)));
    return Array.isArray(list) ? list.filter((n) => n > 0) : [];
  } catch {
    return [];
  }
};
export const recordRunCores = (dir, key, cores) => {
  try {
    const file = coresFile(dir, key);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    writeAtomic(file, JSON.stringify([...lastRunCores(dir, key), cores].slice(-RECORDED_RUNS)));
  } catch {
    /* a charge hint is advice and never fails a task */
  }
};
export const chargeCores = (declared, recorded = []) =>
  recorded.length === 0
    ? declared
    : Math.min(declared, Math.max(Math.ceil(Math.max(...recorded)), Math.ceil(declared / 2), 1));

export const percentile = (values, p) => {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted.length ? sorted[Math.min(sorted.length - 1, Math.floor(p * sorted.length))] : undefined;
};

// CPU seconds per pid of `root` and its descendants, from `ps` (cputime is [dd-][hh:]mm:ss[.ff]).
const cpuSeconds = (text) => {
  const [days, clock] = text.includes('-') ? text.split('-') : ['0', text];
  return Number(days) * 86400 + clock.split(':').reduce((acc, n) => acc * 60 + Number(n), 0);
};
export const treeCpu = (root) => {
  const done = spawnSync('ps', ['-A', '-o', 'pid=,ppid=,cputime='], { encoding: 'utf8' });
  if (done.status !== 0) return new Map();
  const kids = new Map();
  const times = new Map();
  for (const line of done.stdout.split('\n')) {
    const [pid, ppid, time] = line.trim().split(/\s+/);
    if (!time) continue;
    times.set(Number(pid), cpuSeconds(time));
    (kids.get(Number(ppid)) ?? kids.set(Number(ppid), []).get(Number(ppid))).push(Number(pid));
  }
  const tree = new Map();
  for (const todo = [root]; todo.length;) {
    const pid = todo.pop();
    if (times.has(pid)) tree.set(pid, times.get(pid));
    todo.push(...(kids.get(pid) ?? []));
  }
  return tree;
};

// Samples the CPU cores of a process tree every SAMPLE_EVERY_MS from the start (no warm-up: a burst counts). A process that
// exits takes its CPU time from the tree, so only the pids present in both samples count. `result()` is the p90 of the
// samples, or undefined with fewer than MIN_SAMPLES (a short run has no measure).
const SAMPLE_EVERY_MS = 2000;
const MIN_SAMPLES = 3;
const measureCores = (root) => {
  let before = treeCpu(root);
  let at = Date.now();
  const samples = [];
  const timer = setInterval(() => {
    const now = treeCpu(root);
    const t = Date.now();
    let cpu = 0;
    for (const [pid, seconds] of now) if (before.has(pid)) cpu += Math.max(0, seconds - before.get(pid));
    samples.push(cpu / ((t - at) / 1000));
    before = now;
    at = t;
  }, SAMPLE_EVERY_MS);
  timer.unref();
  return {
    result: () => {
      clearInterval(timer);
      return samples.length >= MIN_SAMPLES ? Math.round(percentile(samples, 0.9) * 100) / 100 : undefined;
    },
  };
};

const sumCores = (dir, slots) => {
  let cores = 0;
  for (let i = 0; i < slots; i++) {
    const text = lockText(path.join(dir, `slot-${i}`));
    if (text === undefined || !held(path.join(dir, `slot-${i}`))) continue;
    cores += Number(lockText(path.join(dir, `cores-${Number.parseInt(text, 10)}`))) || MODE_CORES.zero;
  }
  return cores;
};

// Who holds a slot or waits, for tools/nx/status.mjs: `holder-<pid>.json` beside the slot lock (the lock file keeps
// holding only the pid, so older readers still work). The ticket of a waiter carries the same identity and its last
// admission decision.
export const holderFile = (dir, pid = process.pid) => path.join(dir, `holder-${pid}.json`);
const writeAtomic = (file, text) => {
  const tmp = `${file}.${process.pid}.tmp`;
  fs.writeFileSync(tmp, text);
  fs.renameSync(tmp, file);
};

// Whether a slot holder of the Nx run `run` is running an emulator.
const runHasEmulator = (dir, slots, run) => {
  for (let i = 0; i < slots; i++) {
    const text = lockText(path.join(dir, `slot-${i}`));
    if (text === undefined || !held(path.join(dir, `slot-${i}`))) continue;
    try {
      const pid = Number.parseInt(text, 10);
      if (JSON.parse(lockText(holderFile(dir, pid))).run === run) return true;
    } catch {
      /* no identity: not this run's */
    }
  }
  return false;
};

// The live waiters in the order they are served: the merge-slot holder's lane, then a run with no emulator, then the
// highest priority, then the oldest. Dead waiters are removed.
let tickets = 0;

// How often a waiter was passed over: a file of its own beside the ticket (`over-<pid>.<n>`), written only by the
// admitting process under the admit lock. The waiter rewrites its ticket (the decision) at any time, so the count cannot live there.
const overFile = (dir, ticketName) => path.join(dir, `over-${ticketName.slice('wait-'.length)}`);
export const bumpOvertaken = (dir, ticketName) => {
  try {
    writeAtomic(overFile(dir, ticketName), String((Number(lockText(overFile(dir, ticketName))) || 0) + 1));
  } catch {
    /* the waiter is gone */
  }
};

export const orderedWaiters = (dir, slots) => {
  const found = [];
  const mergeBranch = mergeHolderBranch(dir);
  for (const name of fs.readdirSync(dir)) {
    if (name.startsWith('cores-') && !name.endsWith('.tmp') && !alive(Number.parseInt(name.slice(6), 10))) {
      fs.rmSync(path.join(dir, name), { force: true }); // litter of a dead run; sumCores already ignores it
      continue;
    }
    if (!name.startsWith('wait-') || name.endsWith('.tmp')) continue;
    const pid = Number.parseInt(name.slice(5), 10);
    if (!alive(pid)) {
      fs.rmSync(path.join(dir, name), { force: true });
      fs.rmSync(overFile(dir, name), { force: true });
      continue;
    }
    let ticket;
    try {
      ticket = JSON.parse(lockText(path.join(dir, name)));
    } catch {
      continue;
    }
    if (!ticket || typeof ticket !== 'object') continue;
    const runEmpty = Boolean(ticket.run) && !runHasEmulator(dir, slots, ticket.run);
    const rank =
      mergeBranch !== undefined && Array.isArray(ticket.branches) && ticket.branches.includes(mergeBranch)
        ? 2
        : runEmpty
          ? 1
          : 0;
    const overtaken = Number(lockText(overFile(dir, name))) || 0;
    found.push({ ...ticket, overtaken, pid, name, rank, ownRunEmpty: runEmpty });
  }
  return found.sort((x, y) => y.rank - x.rank || y.priority - x.priority || x.at - y.at);
};

// The decision of one round, pure. `waiters` are in serving order and include `me` (a ticket name). The first waiter that
// fits is admitted; one that does not fit (cores, or idle CPU) never blocks those behind it. The one exception keeps a
// coupled head from starving: a waiter that does not fit by cores or fails the idle check (any rank) and
// was overtaken MAX_OVERTAKE times is a barrier, and the running tasks drain until it fits. `idle` is the machine's idle cores from one sample for the whole round, undefined when
// not sampled yet: the result is then { needIdle: true } and the caller samples outside the admit lock and asks again.
// Returns { admit, decision, overtaken: names of the waiters passed over for cores }.
export const selectAdmission = ({ waiters, me, used, inUse, capacity, idle, keep }) => {
  const overtaken = [];
  for (const w of waiters) {
    if (used > 0) {
      if (inUse + w.cores > capacity) {
        if (w.name !== me && w.overtaken >= MAX_OVERTAKE)
          return {
            admit: false,
            decision: { reason: 'behind a higher-priority waiter', head: w.target },
            overtaken: [],
          };
        if (w.name === me)
          return {
            admit: false,
            decision: { needed: w.cores, reason: `cores ${inUse} in use + ${w.cores} > budget ${capacity}` },
            overtaken: [],
          };
        overtaken.push(w.name);
        continue;
      }
      if (!w.ownRunEmpty) {
        if (idle === undefined) return { needIdle: true };
        if (idle < keep + w.cores) {
          if (w.name === me)
            return {
              admit: false,
              decision: {
                idle,
                needed: keep + w.cores,
                reason: `idle ${idle.toFixed(1)} < ${keep + w.cores} (reserve ${keep} + ${w.cores})`,
              },
              overtaken: [],
            };
          // Whatever its rank, a waiter that fails only the idle check is not overtaken without limit.
          if (w.overtaken >= MAX_OVERTAKE)
            return {
              admit: false,
              decision: { reason: 'behind a higher-priority waiter', head: w.target },
              overtaken: [],
            };
          overtaken.push(w.name);
          continue;
        }
      }
    }
    if (w.name === me) return { admit: true, overtaken };
    return { admit: false, decision: { reason: 'behind a higher-priority waiter', head: w.target }, overtaken: [] };
  }
  return { admit: true, overtaken: [] }; // no ticket of ours (never expected): do not stall
};

// One 1 s CPU sample serves every decision of a round: the machine-wide file `idle.json` holds the last one with the
// time it finished (the TTL runs from there) and the time it started (an admission invalidates samples started before it:
// its emulator is not in them yet).
const IDLE_TTL_MS = 1500;
const cachedIdle = (dir) => {
  try {
    const { at, from, idle } = JSON.parse(lockText(path.join(dir, 'idle.json')));
    const admitted = Number(lockText(path.join(dir, 'admitted'))) || 0;
    return Date.now() - at < IDLE_TTL_MS && from >= admitted && Number.isFinite(idle) ? idle : undefined;
  } catch {
    return undefined;
  }
};
const storeIdle = (dir, from, idle) => {
  try {
    writeAtomic(path.join(dir, 'idle.json'), JSON.stringify({ at: Date.now(), from, idle }));
  } catch {
    /* a shared sample is an optimisation */
  }
};

// Take a slot, waiting as long as needed. `task`: { cores, priority, capacity }, the cores of this task, its order
// among the waiters and the core budget; without `live` (a fixed slot count) none of them counts. Returns { lock, admit }: the slot lock and the admit lock, which
// the caller releases at exit (it also expires by itself after the ramp interval), and `headroom`: the admission saw idle
// CPU for this task, so a CPU measure of its run is its own use.
export const acquire = async (
  dir,
  slots,
  live = true,
  log = (line) => console.error(line),
  task = { cores: MODE_CORES.zero, priority: 0, capacity: Infinity },
) => {
  fs.mkdirSync(dir, { recursive: true });
  const ticketName = `wait-${process.pid}.${++tickets}`;
  const ticket = path.join(dir, ticketName);
  const identity = {
    protocol: PROTOCOL_VERSION,
    target: task.target,
    lane: task.lane,
    mode: task.mode,
    branches: task.branches,
    run: task.run,
  };
  if (live)
    writeAtomic(
      ticket,
      JSON.stringify({
        priority: task.priority,
        at: Date.now(),
        cores: task.cores,
        overtaken: 0,
        ...identity,
      }),
    );
  // The last admission decision goes into the ticket, beside the fields other waiters rewrite (overtaken is kept).
  // `keep` leaves an earlier decision in place: a poll that never got the admit lock has no new fact to report.
  // Each refusal kind is traced once per run of that kind (slots-trace.json event `refuse`, args.kind and args.reason).
  let lastKind;
  const traceRefusal = (decision) => {
    const kind = refusalKind(decision?.reason);
    if (kind === lastKind) return;
    lastKind = kind;
    traceEvent('refuse', Date.now(), Date.now(), { kind, reason: decision.reason });
  };
  const decide = (decision, { keep = false } = {}) => {
    traceRefusal(decision);
    if (!live) return;
    try {
      const now = JSON.parse(lockText(ticket));
      if (keep && now.decision) return;
      writeAtomic(ticket, JSON.stringify({ ...now, decision }));
    } catch {
      /* the ticket is advice for status.mjs; a missing one is not an error */
    }
  };
  const startedAt = Date.now();
  const admit = path.join(dir, 'admit');
  let told = false;
  const wait = async (used) => {
    if (!told) {
      told = true;
      log(`waiting for an emulator slot (${used} of ${slots} in use)`);
    }
    await sleep(task.pollMs ?? POLL_MS);
  };
  for (;;) {
    if (!tryLock(admit, ADMIT_MAX_MS)) {
      decide({ reason: 'another waiter is deciding (admit lock held)' }, { keep: true });
      await wait(slotsInUse(dir, slots));
      continue;
    }
    const used = slotsInUse(dir, slots);
    let idle;
    if (used >= slots) {
      decide({ reason: `all ${slots} slots in use` });
      release(admit);
      await wait(used);
      continue;
    }
    let overtaking = [];
    let ownRunEmpty = false;
    let headroom = false;
    if (live) {
      const waiters = orderedWaiters(dir, slots);
      ownRunEmpty = Boolean(waiters.find((w) => w.name === ticketName)?.ownRunEmpty);
      const sample = cachedIdle(dir);
      const verdict = selectAdmission({
        waiters,
        me: ticketName,
        used,
        inUse: sumCores(dir, slots),
        capacity: task.capacity,
        idle: sample,
        keep: task.reserve ?? reserve(),
      });
      if (verdict.needIdle) {
        // Sample outside the admit lock; the next round of every waiter reuses it.
        release(admit);
        const from = Date.now();
        storeIdle(dir, from, await (task.idleCores ?? idleCores)());
        continue;
      }
      if (!verdict.admit) {
        decide(verdict.decision);
        release(admit);
        await wait(used);
        continue;
      }
      // The decision saw idle >= its need: the run starts with headroom, so its CPU use is its own (not contention).
      idle = used > 0 && !ownRunEmpty ? sample : undefined;
      headroom = idle !== undefined;
      overtaking = waiters.filter((w) => verdict.overtaken.includes(w.name));
    }
    for (let i = 0; i < slots; i++) {
      const lock = path.join(dir, `slot-${i}`);
      if (!tryLock(lock)) continue;
      const idleText =
        (idle === undefined ? '' : `, idle ${idle.toFixed(1)} cores`) + (ownRunEmpty ? ", run's first emulator" : '');
      for (const passed of overtaking) bumpOvertaken(dir, passed.name);
      try {
        writeAtomic(holderFile(dir), JSON.stringify({ ...identity, cores: task.cores, at: Date.now() }));
      } catch {
        /* identity is advice for status.mjs */
      }
      if (live) {
        fs.writeFileSync(path.join(dir, 'admitted'), String(Date.now()));
        fs.writeFileSync(path.join(dir, `cores-${process.pid}`), String(task.cores));
        fs.rmSync(ticket, { force: true });
        fs.rmSync(overFile(dir, ticketName), { force: true });
      }
      const waited = (Date.now() - startedAt) / 1000;
      log(`emulator slot taken (${used + 1} of ${slots}${idleText}), emulator slot waited ${Math.round(waited)} s`);
      // Keep the admit lock for the ramp interval; the exit handler releases it earlier if the command ends first.
      if (live) setTimeout(() => release(admit), RAMP_MS).unref();
      else release(admit);
      return { lock, admit, headroom };
    }
    release(admit);
    await wait(used);
  }
};

export const release = (lock) => {
  if (lockText(lock) === String(process.pid)) fs.rmSync(lock, { force: true });
};

// The files of this process beside the slot: its core count and its place in the queue.
const releaseOwn = (dir) => {
  try {
    for (const name of fs.readdirSync(dir))
      if (
        name === `cores-${process.pid}` ||
        name === `holder-${process.pid}.json` ||
        name.startsWith(`wait-${process.pid}.`) ||
        name.startsWith(`over-${process.pid}.`)
      )
        fs.rmSync(path.join(dir, name), { force: true });
  } catch {
    /* no slot directory yet */
  }
};

// The kind of an admission refusal, for the trace: why a task waits while the machine looks idle (a serial-looking gate).
export const refusalKind = (reason = '') => {
  if (/^all \d+ slots in use/.test(reason)) return 'slots-full';
  if (reason.startsWith('cores ')) return 'core-budget';
  if (reason.startsWith('idle ')) return 'idle-reserve';
  if (/admit lock held/.test(reason)) return 'ramp-lock';
  if (/higher-priority/.test(reason)) return 'behind-waiter';
  return 'other';
};

// One whole line per event in one append: safe with concurrent writers (JSON lines; tools/nx/gate-history.mjs converts).
const traceEvent = (name, startMs, endMs, args) => {
  const dir = process.env.DIGI_TRACE_DIR;
  if (!dir) return;
  const tid = process.env.NX_TASK_TARGET_PROJECT
    ? `${process.env.NX_TASK_TARGET_PROJECT}:${process.env.NX_TASK_TARGET_TARGET}`
    : path.basename(process.argv.slice(process.argv.indexOf('--') + 1).join(' ')).slice(0, 80);
  const event = { name, ph: 'X', ts: startMs * 1000, dur: (endMs - startMs) * 1000, pid: 'emulator slots', tid };
  if (args) event.args = args;
  try {
    fs.mkdirSync(dir, { recursive: true });
    fs.appendFileSync(path.join(dir, 'slots-trace.json'), `${JSON.stringify(event)}\n`);
  } catch {
    /* a trace is advice and never fails a task */
  }
};

// One JSON line per retry event in the gate trace dir; tools/nx/gate-history.mjs reads it.
const recordRetry = (event) => {
  const dir = process.env.DIGI_TRACE_DIR;
  if (!dir) return;
  try {
    fs.mkdirSync(dir, { recursive: true });
    fs.appendFileSync(path.join(dir, 'retries.jsonl'), `${JSON.stringify(event)}\n`);
  } catch {
    /* a record is advice and never fails a task */
  }
};

// The ticket of a task: its mode is the declared one (DIGI_EMU_DSP), never inferred from the cores (DIGI_EMU_RUNS multiplies them
// and a small DIGI_BUDGET caps them).
export const taskOf = (env, dir, target, lane, branches = []) => {
  const mode = taskMode(env);
  const declared = taskCores(env);
  const key = coresKey(target, mode, env.DIGI_EMU_RUNS || 1);
  return {
    coresKey: key,
    cores: chargeCores(declared, lastRunCores(dir, key)),
    capacity: coreCapacity(env),
    priority: lastRunSeconds(dir, target) ?? GUESS_SECONDS[mode],
    target,
    lane,
    mode,
    branches,
    run: env.DIGI_RUN_DIR || undefined,
  };
};

// One code version per clone: the queue and the holder files are shared by all worktrees, so a lane running another copy of
// this file speaks another protocol. The copy with the higher PROTOCOL_VERSION runs: a copy whose version is lower than the main
// worktree's runs the main worktree's instead (once; the child has DIGI_EMU_SLOT_SHIM set). A tie, or a missing or unreadable
// main copy, keeps the own copy. Copies older than this shim cannot be redirected.
const mainCopy = () => {
  const done = spawnSync('git', ['rev-parse', '--git-common-dir'], { encoding: 'utf8' });
  if (done.status !== 0) return undefined;
  const common = path.resolve(done.stdout.trim());
  return path.basename(common) === '.git' ? path.join(path.dirname(common), 'tools/devtools/emu-slot.mjs') : undefined;
};
const versionOf = (text) => {
  const found = /export const PROTOCOL_VERSION = (\d+);/.exec(text);
  return found ? Number(found[1]) : 0; // a copy without the constant predates it
};
// The copy to run: the main one when its version is higher, else undefined (keep own).
export const chooseCopy = (ownText, mainText) => {
  if (mainText === undefined) return undefined;
  return versionOf(mainText) > versionOf(ownText) ? 'main' : undefined;
};
export const redirectTarget = (own, main, env = process.env) => {
  if (env.DIGI_EMU_SLOT_SHIM || env.DIGI_EMU_SLOT_DIR || !main) return undefined;
  try {
    if (fs.realpathSync(main) === fs.realpathSync(own)) return undefined;
    return chooseCopy(fs.readFileSync(own, 'utf8'), fs.readFileSync(main, 'utf8')) ? main : undefined;
  } catch {
    return undefined;
  }
};
// Signals the wrapper passes on to its child.
const FORWARDED = ['SIGTERM', 'SIGINT', 'SIGHUP'];

// Runs the main worktree's copy through the loader, which falls back to the own copy itself when the main one does not load.
// Resolves false only when the loader process cannot be spawned (the caller then runs its own copy); otherwise the process
// exits with the child's status, unchanged.
const redirect = (main, own) =>
  new Promise((resolve) => {
    console.error(
      `emu-slot: the main worktree's copy has a higher protocol version; running ${main} (one code version per clone)`,
    );
    const loader = fileURLToPath(new URL('./emu-slot-loader.mjs', import.meta.url));
    const child = spawn(process.execPath, [loader, main, own, ...process.argv.slice(2)], {
      stdio: 'inherit',
      env: { ...process.env, DIGI_EMU_SLOT_SHIM: '1' },
    });
    for (const signal of FORWARDED) process.on(signal, () => child.kill(signal));
    const fallback = (why) => {
      console.error(`emu-slot: ${why}; running this copy instead`);
      resolve(false);
    };
    child.on('error', (error) => fallback(error.message));
    child.on('close', (code, signal) => {
      process.exit(code ?? 128 + (constants.signals[signal] ?? 0));
    });
  });

// An emulator run holds one shared benchlock slot (tools/nx/bench-lock.mjs), taken before the emulator slot is asked for, so a
// task that waits for the lock holds no emulator slot. Runs this wrapper again under the slot; resolves with its exit status.
const runUnderBenchlock = (argv) =>
  new Promise((resolve) => {
    const project = process.env.NX_TASK_TARGET_PROJECT;
    const label = project ? `emu ${project}:${process.env.NX_TASK_TARGET_TARGET}` : 'emu';
    const command = underBenchlock(label, [process.execPath, fileURLToPath(import.meta.url), ...argv]);
    // Emulator tasks are as many as the emulator slots, more than the default build slots: the default is the emulator slot
    // count, so a gate's tasks do not queue behind a build count. An explicit DIGI_BENCH_SLOTS wins.
    const env = { ...process.env, DIGI_BENCH_SLOTS: process.env.DIGI_BENCH_SLOTS || String(slotCount()) };
    const child = spawn(command[0], command.slice(1), { stdio: 'inherit', env });
    for (const signal of FORWARDED) process.on(signal, () => child.kill(signal));
    child.on('error', (error) => {
      console.error(`emu-slot: ${error.message}`);
      resolve(127);
    });
    child.on('close', (code, signal) => resolve(code ?? 128 + (constants.signals[signal] ?? 0)));
  });

export const main = async () => {
  const other = redirectTarget(fileURLToPath(import.meta.url), mainCopy());
  if (other && (await redirect(other, fileURLToPath(import.meta.url)))) return;
  const argv = process.argv.slice(2);
  const split = argv.indexOf('--');
  const cmd = split < 0 ? [] : argv.slice(split + 1);
  if (!cmd.length) {
    console.error('usage: node tools/devtools/emu-slot.mjs -- <command...>');
    process.exit(2);
  }
  if (needsBenchlock()) process.exit(await runUnderBenchlock(argv));
  let child;
  let signalled;
  const forward = (signal) => {
    signalled = signal;
    if (child) child.kill(signal);
    else process.exit(128 + constants.signals[signal]); // still waiting: no slot to release
  };
  for (const signal of FORWARDED) process.on(signal, () => forward(signal));
  const enteredAt = Date.now();
  const target = process.env.NX_TASK_TARGET_PROJECT
    ? `${process.env.NX_TASK_TARGET_PROJECT}:${process.env.NX_TASK_TARGET_TARGET}`
    : cmd.join(' ').slice(0, 80);
  const dir = slotDir();
  const lane = laneRoot();
  const task = taskOf(process.env, dir, target, lane, laneBranches(lane));
  process.on('exit', () => releaseOwn(dir));
  const { lock, admit, headroom } = await acquire(dir, slotCount(), liveCheck(), undefined, task);
  const takenAt = Date.now();
  traceEvent('wait', enteredAt, takenAt);
  process.on('exit', () => {
    release(lock);
    release(admit);
  });
  if (signalled) process.exit(128 + constants.signals[signalled]);
  // The command runs with piped output (forwarded as it comes); the tail of it decides whether a failure is a
  // load symptom that earns one rerun (tools/nx/retry.mjs).
  const attempt = (n) => {
    let tail = '';
    const { DIGI_EMU_SLOT_SHIM: _shim, ...env } = process.env; // the shim marker is for emu-slot only
    child = spawn(cmd[0], cmd.slice(1), { stdio: ['inherit', 'pipe', 'pipe'], env });
    child.on('error', (error) => {
      console.error(`emu-slot: ${error.message}`);
      process.exit(127);
    });
    const keep = (stream, sink) =>
      stream.on('data', (chunk) => {
        sink.write(chunk);
        tail = (tail + chunk).slice(-MAX_TAIL);
      });
    const measure = measureCores(child.pid);
    keep(child.stdout, process.stdout);
    keep(child.stderr, process.stderr);
    child.on('close', (code, signal) => {
      const measured = measure.result();
      const status = code ?? 128 + (constants.signals[signal] ?? 0);
      const decision = signalled ? { retry: false } : retryDecision({ status, attempt: n, output: tail });
      if (decision.retry) {
        console.error(`emu-slot: RETRY ${target}: load symptom "${decision.symptom}"; rerunning once`);
        recordRetry({ target, symptom: decision.symptom, attempt: n, retried: true });
        attempt(n + 1);
        return;
      }
      if (n > 1) {
        const passed = status === 0;
        console.error(`emu-slot: retry of ${target} ${passed ? 'passed' : `failed (exit ${status})`}`);
        recordRetry({ target, attempt: n, passed });
      }
      traceEvent('run', takenAt, Date.now());
      if (status === 0 && liveCheck()) {
        recordRunSeconds(dir, target, (Date.now() - takenAt) / 1000);
        if (measured !== undefined && headroom) recordRunCores(dir, task.coresKey, measured);
      }
      process.exit(status);
    });
  };
  attempt(1);
};

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
