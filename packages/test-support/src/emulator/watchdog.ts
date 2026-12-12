import fs from 'node:fs';
import path from 'node:path';
import { isLoading } from '@digi/dk-session';

/** The status fields the watchdog reads (the daemon's `status` reply has more). */
interface WatchedStatus {
  mode?: string;
  job?: { icount?: number } | null;
  epoch?: unknown;
  dsp_frames?: unknown;
  cf?: { mainloop_hits?: unknown; icount?: unknown; pc?: unknown };
  audio?: { frames?: unknown } | null;
}

const FIELDS = ['epoch', 'dsp_frames', 'cf.mainloop_hits', 'audio.frames', 'cf.icount', 'job.icount'];

/** The part of a session the watchdog uses. */
export interface WatchedSession {
  /** The daemon status; only `mode`, `job`, `epoch`, `dsp_frames`, `cf.mainloop_hits`, `cf.icount`, `cf.pc`, `audio.frames` and `job.icount` are read. */
  status(): Promise<object>;
  /** The same status over a second connection, used when present: a `firmware.load` on the main connection does not delay it. */
  watchStatus?(): Promise<object>;
  close(): Promise<void>;
  /** Closing its socket fails the pending RPCs at once, with `reason` when given. */
  client?: { close(reason?: Error): void };
  runDir?: string;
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
  log?: (line: string) => void;
}

/** The default count of stalled polls; with the 5 s poll that is the 120 s the watchdog used to wait, but a slow host does not shorten it. */
const DEFAULT_STALLED_POLLS = 24;

/**
 * The liveness of one emulator session, and the only judge of "it stopped": every operation on the session waits with no deadline of its own, and
 * this closes the session, failing each pending call with one error that names the stalled counters, when STALLEDPOLLS status polls in a row
 * were answered and none showed a counter move. Progress is any change of the DSP frames, the main loop hits, the audio frames and the epoch,
 * and, only while a job runs (`job` in the status: cold boot, card load or stepping), the ColdFire instruction count (`cf.icount`) and the job's
 * count (`job.icount`: a cold boot moves only these). The counts are not monotonic (a soft reset or a snapshot restore lowers them): a change in
 * either direction is progress. A paused emulator without a job is idle on purpose (host work between steps) and resets the count.
 *
 * A poll that is slow, fails or never answers is unknown, not stalled: it counts for nothing, so a loaded host (replies slower than the poll
 * interval, counters still moving) never trips it. What no reply can show is left to the per-test backstop of the vitest setup.
 */
export function startNoProgressWatchdog(session: WatchedSession, options: WatchdogOptions = {}): Watchdog {
  const intervalMs = options.intervalMs ?? 5000;
  const limit = options.stalledPolls ?? Number(process.env.DIGI_NO_PROGRESS_POLLS ?? DEFAULT_STALLED_POLLS);
  if (limit <= 0) return { stop() {}, tripped: undefined };
  const log =
    options.log ?? ((line: string) => console.error(`${line} [${session.runDir ?? 'session'}, limit ${limit} polls]`));
  let lastKey: string | undefined;
  let stalled = 0;
  let stopped = false;
  let busy = false;
  let tripped: string | undefined;
  let lastParts: unknown[] | undefined;
  /** The progress fields that changed during the session: the log shows them at stop when DIGI_WATCHDOG_LOG is set. */
  const moved = new Set<string>();

  const trip = (status: WatchedStatus, parts: unknown[]): void => {
    const { dsp_frames: frames, cf, job } = status;
    const named = FIELDS.flatMap((field, i) => (parts[i] === undefined ? [] : [`${field}=${String(parts[i])}`])).join(
      ', ',
    );
    const pc =
      cf?.pc === undefined ? '' : `, last pc ${typeof cf.pc === 'number' ? `0x${cf.pc.toString(16)}` : String(cf.pc)}`;
    tripped = `no emulated progress in ${stalled} answered status polls (stalled counters: ${named || 'none read'}; frames ${frames}, mainloop ${cf?.mainloop_hits}, icount ${cf?.icount}, job ${JSON.stringify(job)}${pc})`;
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

  const tick = async (): Promise<void> => {
    if (busy || stopped) return;
    busy = true;
    try {
      const status = (await (session.watchStatus ? session.watchStatus() : session.status())) as
        WatchedStatus | undefined;
      if (stopped || !status) return;
      // A cold boot or card load is a job too: a paused daemon that loads is not idle.
      if (status.mode === 'paused' && !isLoading(status)) {
        stalled = 0;
        return;
      }
      // The instruction counts are progress only while a job runs: a firmware that spins after its boot
      // moves them too, and the frame and main loop counters are what show it stuck.
      const loading = isLoading(status);
      const parts = [
        status.epoch,
        status.dsp_frames,
        status.cf?.mainloop_hits,
        status.audio?.frames,
        loading ? status.cf?.icount : undefined,
        loading ? status.job?.icount : undefined,
      ];
      const key = parts.join('|');
      if (key !== lastKey) {
        if (lastParts) parts.forEach((value, i) => value !== lastParts![i] && moved.add(FIELDS[i]!));
        lastParts = parts;
        lastKey = key;
        stalled = 0;
      } else {
        stalled += 1;
        if (stalled >= limit) trip(status, parts);
      }
    } catch {
      /* An unanswered poll is unknown: it neither counts as a stall nor as progress. */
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
