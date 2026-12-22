import fs from 'node:fs';
import path from 'node:path';
import { execFile } from 'node:child_process';
import { isLoading, StallCounter, unansweredLimit } from '@digi/dk-session';

/** The status fields the watchdog reads (the daemon's `status` reply has more). */
interface WatchedStatus {
  mode?: string;
  job?: { icount?: number; holder_advance?: number } | null;
  epoch?: unknown;
  dsp_frames?: unknown;
  cf?: { mainloop_hits?: unknown; icount?: unknown; pc?: unknown };
  audio?: { frames?: unknown } | null;
}

const FIELDS = [
  'epoch',
  'dsp_frames',
  'cf.mainloop_hits',
  'audio.frames',
  'cf.icount',
  'job.icount',
  'job.holder_advance',
];

/** The part of a session the watchdog uses. */
export interface WatchedSession {
  /** The daemon status; only `mode`, `job`, `epoch`, `dsp_frames`, `cf.mainloop_hits`, `cf.icount`, `cf.pc`, `audio.frames`, `job.icount` and `job.holder_advance` are read. */
  status(): Promise<object>;
  /** The same status over a second connection, used when present: a `firmware.load` on the main connection does not delay it. */
  watchStatus?(): Promise<object>;
  close(): Promise<void>;
  /** Closing its socket fails the pending RPCs at once, with `reason` when given. */
  client?: { close(reason?: Error): void };
  /** Why the control socket ended; null while it is open (a socket that closed or failed trips the watchdog at once). */
  closedReason?(): Error | null;
  /** The oldest wait in flight that can end only when the guest runs (an emulated-clock or firmware-event wait), or undefined. */
  guestWait?(): string | undefined;
  runDir?: string;
  /** The daemon's process id, when known: an unanswered poll then counts only while the daemon's CPU time stands still (see `startNoProgressWatchdog`). */
  daemonPid?(): number | undefined;
}

/** The accumulated CPU time of a process as `ps` prints it (changes whenever the process runs), or undefined when it cannot be read. */
function cpuTimeOf(pid: number): Promise<string | undefined> {
  return new Promise((resolve) => {
    execFile('ps', ['-o', 'time=', '-p', String(pid)], (error, out) =>
      resolve(error ? undefined : out.trim() || undefined),
    );
  });
}

export interface Watchdog {
  stop(): void;
  /** The message written when the watchdog closed the session; undefined before. */
  readonly tripped: string | undefined;
}

export interface WatchdogOptions {
  /** How often a status poll starts (a poll still waiting for its reply is not repeated). */
  intervalMs?: number;
  /** How many answered polls in a row may show no counter moving before the session is closed (default DIGI_NO_PROGRESS_POLLS or 24, 0 turns it off). */
  stalledPolls?: number;
  /** How many polls in a row may get no reply at all (the next one falls due while the last is outstanding) before the session is closed (default 1.5 times the stalled polls). */
  unansweredPolls?: number;
  /** Reads the daemon's CPU time as a string that changes when it runs (default: `ps`); a seam for tests. */
  cpuTime?: (pid: number) => Promise<string | undefined>;
  /** How long (ms) a status poll may stay unanswered whatever the daemon's CPU time does (default 10 minutes, above the longest gap a loaded host showed, about 3 minutes): a spinning daemon with a dead control thread. */
  silentMs?: number;
  log?: (line: string) => void;
}

/** The default count of stalled polls; with the 5 s poll that is the 120 s the watchdog used to wait, but a slow host does not shorten it. */
const DEFAULT_STALLED_POLLS = 24;

/** The poll interval in ms. */
const DEFAULT_POLL_MS = 5000;

/**
 * The liveness of one emulator session, and the only judge of "it stopped": every operation on the session waits with no deadline of its own, and
 * this closes the session, failing each pending call with one error, in four cases:
 *
 * - STALLEDPOLLS status polls in a row were answered and none showed a counter move. Progress is any change of the DSP frames, the main loop
 *   hits, the audio frames and the epoch, and, only while a job runs (`job` in the status: cold boot, card load or stepping), the ColdFire
 *   instruction count (`cf.icount`), the job's count (`job.icount`: a cold boot moves only these) and, for a boot that waits for another process's boot of
 *   the same snapshot, how far that boot has advanced (`job.holder_advance`; it stops moving when the holder stalls, which ends in a trip or a takeover). The counts are not monotonic (a soft
 *   reset or a snapshot restore lowers them): a change in either direction is progress.
 * - The control socket closed or failed (`closedReason`): at the next poll, whatever it answered.
 * - UNANSWEREDPOLLS polls in a row got no reply (a poll still outstanding when the next falls due counts): a deadlocked or SIGSTOPped daemon.
 *   One reply, however late, resets it, so a loaded host that answers slowly never trips; so does a daemon whose CPU time moved since the
 *   last unanswered poll (`daemonPid`): a starved control thread on a loaded host is a daemon that runs, a stopped or deadlocked one is not; a reply that is an error does the same (the socket
 *   is alive).
 * - The emulator is paused with no job and a wait that needs the guest to run is pending (`guestWait`: an emulated-clock or firmware-event wait,
 *   declared with `Session.awaitingGuest`): it can never end, and counts like a stalled poll. A paused emulator with no such wait is idle on
 *   purpose (host work between steps, memory reads) and resets the count.
 *
 * What counters moving cannot show (a livelock: the firmware spins and a wait never sees its event) is left to the per-test backstop of the
 * vitest setup.
 */
export function startNoProgressWatchdog(session: WatchedSession, options: WatchdogOptions = {}): Watchdog {
  if (process.env.DIGI_NO_PROGRESS_MS !== undefined)
    throw new Error(
      `DIGI_NO_PROGRESS_MS is replaced by DIGI_NO_PROGRESS_POLLS (N polls of ${DEFAULT_POLL_MS} ms): unset it and set DIGI_NO_PROGRESS_POLLS`,
    );
  const intervalMs = options.intervalMs ?? DEFAULT_POLL_MS;
  const limit = options.stalledPolls ?? Number(process.env.DIGI_NO_PROGRESS_POLLS ?? DEFAULT_STALLED_POLLS);
  if (limit <= 0) return { stop() {}, tripped: undefined };
  const missedLimit = options.unansweredPolls ?? unansweredLimit(limit);
  const log =
    options.log ?? ((line: string) => console.error(`${line} [${session.runDir ?? 'session'}, limit ${limit} polls]`));
  const looks = new StallCounter();
  let stalled = 0;
  let stopped = false;
  let busy = false;
  let tripped: string | undefined;
  let lastParts: unknown[] | undefined;
  let lastCpu: string | undefined;
  /** Polls in a row that fell due with the last one still outstanding, whatever the CPU time did. */
  let silent = 0;
  const silentLimit = Math.ceil((options.silentMs ?? 600_000) / intervalMs);
  /** The progress fields that changed during the session: the log shows them at stop when DIGI_WATCHDOG_LOG is set. */
  const moved = new Set<string>();

  const close = (message: string): void => {
    tripped = message;
    stopped = true;
    clearInterval(timer);
    const line = `watchdog: ${tripped}`;
    log(line);
    try {
      if (session.runDir) fs.appendFileSync(path.join(session.runDir, 'watchdog.log'), `${line}\n`);
    } catch {
      /* The artifact is optional. */
    }
    try {
      session.client?.close(new Error(tripped));
    } catch {
      /* Already closed. */
    }
    void session.close().catch(() => {});
  };

  const trip = (status: WatchedStatus, parts: unknown[], waiting: string | undefined): void => {
    const { dsp_frames: frames, cf, job } = status;
    const named = FIELDS.flatMap((field, i) =>
      parts[i] === undefined ? [] : [`${field}=${JSON.stringify(parts[i])}`],
    ).join(', ');
    const pc =
      cf?.pc === undefined
        ? ''
        : `, last pc ${typeof cf.pc === 'number' ? `0x${cf.pc.toString(16)}` : JSON.stringify(cf.pc)}`;
    const why = waiting === undefined ? '' : `waiting on a paused emulator: ${waiting}; `;
    close(
      `${why}no emulated progress in ${stalled} answered status polls (stalled counters: ${named || 'none read'}; frames ${frames}, mainloop ${cf?.mainloop_hits}, icount ${cf?.icount}, job ${JSON.stringify(job)}${pc})`,
    );
  };

  const tick = async (): Promise<void> => {
    if (stopped) return;
    const ended = session.closedReason?.();
    if (ended) return close(`the control socket closed: ${ended.message}`);
    if (busy) {
      // the last poll is still outstanding at the next one's due time
      silent += 1;
      if (silent >= silentLimit) {
        return close(
          `no reply to a status poll for ${silent} polls of ${intervalMs} ms, whatever the daemon's CPU time did (a dead control thread?)`,
        );
      }
      const pid = session.daemonPid?.();
      if (pid !== undefined) {
        const cpu = await (options.cpuTime ?? cpuTimeOf)(pid);
        if (cpu !== undefined && lastCpu !== undefined && cpu !== lastCpu) {
          lastCpu = cpu;
          looks.reply();
          return;
        }
        lastCpu ??= cpu;
      }
      const unanswered = looks.miss();
      if (unanswered >= missedLimit)
        close(`no reply to ${unanswered} status polls in a row of ${intervalMs} ms (a deadlocked or stopped daemon?)`);
      return;
    }
    busy = true;
    try {
      const status = (await (session.watchStatus ? session.watchStatus() : session.status())) as
        WatchedStatus | undefined;
      looks.reply();
      silent = 0;
      if (stopped || !status) return;
      // A cold boot or card load is a job too: a paused daemon that loads is not idle.
      const loading = isLoading(status);
      const waiting = status.mode === 'paused' && !loading ? session.guestWait?.() : undefined;
      if (status.mode === 'paused' && !loading && waiting === undefined) {
        stalled = 0;
        looks.idle();
        return;
      }
      // The instruction counts are progress only while a job runs: a firmware that spins after its boot
      // moves them too, and the frame and main loop counters are what show it stuck.
      const parts = [
        status.epoch,
        status.dsp_frames,
        status.cf?.mainloop_hits,
        status.audio?.frames,
        loading ? status.cf?.icount : undefined,
        loading ? status.job?.icount : undefined,
        loading ? status.job?.holder_advance : undefined,
      ];
      stalled = looks.look(parts.join('|'));
      if (stalled === 0) {
        if (lastParts) parts.forEach((value, i) => value !== lastParts![i] && moved.add(FIELDS[i]!));
        lastParts = parts;
      } else if (stalled >= limit) trip(status, parts, waiting);
    } catch {
      // An error reply shows the socket is alive: not unanswered, and neither a stall nor progress. A closed socket ends the session.
      looks.reply();
      silent = 0;
      const ended = session.closedReason?.();
      if (ended && !stopped) close(`the control socket closed: ${ended.message}`);
    } finally {
      busy = false;
    }
  };

  const timer = setInterval(() => void tick(), intervalMs);
  timer.unref();
  return {
    stop() {
      if (!stopped && process.env.DIGI_WATCHDOG_LOG) log(`watchdog: progress moved: ${[...moved].join(',') || 'none'}`);
      stopped = true;
      clearInterval(timer);
    },
    get tripped() {
      return tripped;
    },
  };
}

/** Runs one setup STEP of a rig (session start, firmware load, baseline). The no-progress watchdog is the limit of a step, not a wall
 * deadline: when it closed the session, the step's own error is only a symptom ("controller stopped"), so the failure names the step
 * that stalled and the watchdog's last status. One helper for every setup wait site of the rigs. */
export async function inStep<T>(step: string, watchdog: () => Watchdog | undefined, run: () => Promise<T>): Promise<T> {
  try {
    return await run();
  } catch (error) {
    const stalled = watchdog()?.tripped;
    if (stalled) throw new Error(`rig setup stalled in ${step}: ${stalled}`, { cause: error });
    throw error;
  }
}
