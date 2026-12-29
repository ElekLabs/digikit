// The MIDI of the app's selected target, for a player (the desktop's MIDI Controller): channel messages on the link that the target's
// session already has, so no second port is opened. This is the one owner that says when the target takes them, and it ends the notes that
// sound. What a link does with a message is the transport's matter (`DkTransport.sendMidi`): nothing here asks what kind of target it is.
// It takes them only from a target that has answered on this connection (connection-state.ts, `owed`); while a player wants it, this asks.
// It stands beside target.ts because what closes the MIDI is the app's: its target switch, its jobs and its connection.
// Host tests: tests/target-midi.test.ts.
import { createEffect, createMemo, createSignal, on, onCleanup, untrack, type Accessor } from 'solid-js';
import { RPC_PING, type DkSession } from '@digi/dk-session';
import type { OnPageLeave } from '../host/page-leave.ts';
import { holdsTarget } from '../jobs/jobs-core.ts';
import type { JobsApp } from '../jobs/jobs.ts';
import type { TargetHold } from '../target-ops/ops.ts';
import type { AnswerOwed, ConnectionApp } from './connection-state.ts';
import { targetLabel, type TargetApp, type TargetBinding } from './target.ts';

/** How long the way out of the app waits for the note offs. */
const LEAVE_MS = 300;
/** The wait for one Ping, and between two. */
const PING_MS = 1500;
const ASK_MS = 1000;

const OWED: Record<AnswerOwed, (name: string) => string> = {
  first: (name) => `Waiting for ${name} to answer.`,
  lost: (name) => `${name} is not connected.`,
  update: (name) => `${name} has not answered since the update.`,
  failed: (name) => `${name} has not answered since the last task failed.`,
};

/** Why the target takes no MIDI now; '' when it does. The list is the same for every target. */
export function midiOffReason(state: {
  /** The target's name; undefined: no target. */
  name: string | undefined;
  switching: boolean;
  /** What the target itself is doing (`RunOps.hold`). */
  hold: TargetHold | undefined;
  /** What has the target to itself: a transfer, a flash, a backup, an audition. */
  job: string | undefined;
  /** Why it still owes an answer. */
  owed: AnswerOwed | undefined;
}): string {
  const { name, switching, hold, job, owed } = state;
  if (switching) return 'The target is switching.';
  if (name === undefined) return 'No target is selected.';
  if (hold?.kind === 'starting') return `${name} is starting.`;
  if (job !== undefined) return `${job} is running. MIDI starts again when it ends.`;
  if (hold?.kind === 'stopped') return `${name} is not connected.`;
  if (hold?.kind === 'paused') return `${name} is paused.`;
  return owed ? OWED[owed](name) : '';
}

/** What `message` starts or ends: the key of what sounds, and the message that ends it (none: `message` ends it). */
function sounding([status = 0, one = 0, two = 0]: Uint8Array): [string, number[] | undefined] | undefined {
  const channel = status & 0x0f;
  const kind = status & 0xf0;
  if (kind === 0x90 && two > 0) return [`note ${channel} ${one}`, [0x80 | channel, one, 0]];
  if (kind === 0x80 || kind === 0x90) return [`note ${channel} ${one}`, undefined];
  // the sustain pedal: held, it keeps released notes sounding
  if (kind === 0xb0 && one === 64) return [`sustain ${channel}`, two >= 64 ? [status, 64, 0] : undefined];
  return undefined;
}

/** One use of the selected target's session: from the first message until the MIDI is off again. */
interface Link {
  binding: TargetBinding;
  opening: Promise<DkSession>;
  session?: DkSession;
  /** The message that ends each thing that sounds. */
  ends: Map<string, Uint8Array>;
  /** Take the release out of the target switch's steps. */
  forget: () => void;
}

export function createTargetMidi(options: {
  target: Pick<TargetApp, 'target' | 'switching' | 'bindSession' | 'openPort'>;
  jobs: Pick<JobsApp, 'jobs'>;
  connection: Pick<ConnectionApp, 'owed' | 'heard' | 'doubt'>;
  hold: Accessor<TargetHold | undefined>;
  onPageLeave: OnPageLeave;
}) {
  const { target, switching, bindSession, openPort } = options.target;
  const { owed, heard, doubt } = options.connection;
  const port = createMemo(() => {
    const t = target();
    return t.kind === 'midi' ? t.port : undefined;
  });
  const name = createMemo(() => (target().kind === 'none' ? undefined : targetLabel(target())));
  /** Work outside the jobs that has the target (`claim`). */
  const [claims, setClaims] = createSignal<readonly { label: string }[]>([]);
  const running = () => {
    const emulator = target().kind === 'emulator';
    return claims()[0]?.label ?? options.jobs.jobs().list.find((job) => holdsTarget(job.group, emulator))?.label;
  };
  const state = () => ({ name: name(), switching: switching(), hold: options.hold(), job: running() });
  const blocked = createMemo(() => midiOffReason({ ...state(), owed: undefined }));
  const off = createMemo(() => midiOffReason({ ...state(), owed: owed() }));

  let link: Link | undefined;
  let releasing = Promise.resolve();

  /**
   * End what sounds, on the connection it was sent on, and let go of it: nothing of it is sent again. The note offs leave at once where the
   * session is open, and are tried once more when that fails. A connection that is gone takes none, which is no error. Safe to repeat.
   */
  function release(): Promise<void> {
    const old = link;
    if (!old) return releasing;
    link = undefined;
    old.forget();
    const { session, ends } = old;
    if (session && ends.size) {
      const offs = [...ends.values()];
      releasing = session
        .endMidi(offs)
        .catch(() => session.endMidi(offs))
        .catch(() => {});
    }
    return releasing;
  }

  function open(): Link {
    const binding = bindSession();
    const forget = binding.beforeLeave(release);
    return { binding, opening: binding.session(), ends: new Map(), forget };
  }

  createEffect(() => {
    if (off()) void release();
  });
  createEffect(on(target, () => void release(), { defer: true }));
  onCleanup(options.onPageLeave({ left: () => void release() }));
  onCleanup(() => void release());

  /** How many players want the target's MIDI: only then is it asked for an answer, as the Ping opens its port. */
  const [wanted, setWanted] = createSignal(0);
  const asking = createMemo(() => wanted() > 0 && !!owed() && !blocked());
  createEffect(() => {
    if (!asking()) return;
    target(); // another target is asked anew
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const ask = async () => {
      try {
        const binding = bindSession();
        const session = await binding.session();
        // the stock identify request: a device without the runtime answers it too
        await session.rpc(RPC_PING, undefined, PING_MS);
        binding.check();
        if (live) return heard();
      } catch {
        // no answer yet
      }
      if (live) timer = setTimeout(() => void ask(), ASK_MS);
    };
    void untrack(ask);
    onCleanup(() => {
      live = false;
      clearTimeout(timer);
    });
  });

  return {
    name,
    /** The MIDI port of the selected target. */
    port,
    /** The MIDI port the app has open: the target's, or the one the Log follows. */
    openPort,
    off,
    release,
    /** For the ways out of the app: `release`, waited for a short time only. */
    leave: (): Promise<void> =>
      Promise.race([release(), new Promise<void>((resolve) => setTimeout(resolve, LEAVE_MS))]),
    /** Ask the target for the answer it owes, until the returned call. */
    want(): () => void {
      setWanted((n) => n + 1);
      return () => void setWanted((n) => n - 1);
    },
    /**
     * Work of `label` has the target to itself (an audition records it): what sounds ends now and nothing more is taken, until the returned
     * call. With `failed` the target then owes an answer, as after a failed job.
     */
    claim(label: string): (failed?: boolean) => void {
      const claim = { label };
      setClaims((all) => [...all, claim]);
      void release();
      return (failed) => {
        if (failed) doubt('failed');
        setClaims((all) => all.filter((c) => c !== claim));
      };
    },
    /** Send `messages` to the selected target; false: it takes none now, and they are not kept. */
    async send(messages: readonly Uint8Array[]): Promise<boolean> {
      if (off()) return false;
      if (link && link.binding.target !== target()) void release();
      const mine = (link ??= open());
      try {
        mine.session ??= await mine.opening;
        if (link !== mine || off()) return false;
        /** The note offs of this call, each forgotten only once it is sent. */
        const ending: [string, Uint8Array | undefined][] = [];
        for (const message of messages) {
          const change = sounding(message);
          if (!change) continue;
          const [key, end] = change;
          if (end) mine.ends.set(key, Uint8Array.from(end));
          else ending.push([key, mine.ends.get(key)]);
        }
        await mine.session.sendMidi(messages);
        // a later note on of the same key has an end of its own, which stays
        for (const [key, end] of ending) if (mine.ends.get(key) === end) mine.ends.delete(key);
        return true;
      } catch (error) {
        // a link that is no longer the one in use has nothing to say: the target was switched or lost
        if (link !== mine) return false;
        if (!mine.session) void release();
        throw error;
      }
    },
  };
}

export type TargetMidi = ReturnType<typeof createTargetMidi>;
