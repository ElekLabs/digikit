// The MIDI of the app's selected target, for a player (the desktop's MIDI Controller): channel messages on the link that the target's
// session already has, so no second port is opened. This is the one owner that says when the target takes them, and it ends the notes that
// sound. What a link does with a message is the transport's matter (`DkTransport.sendMidi`): nothing here asks what kind of target it is.
// It stands beside target.ts because what closes the MIDI is the app's: its target switch, its jobs and its connection.
// Host tests: tests/target-midi.test.ts.
import { createEffect, createMemo, on, onCleanup, type Accessor } from 'solid-js';
import type { DkSession } from '@digi/dk-session';
import type { JobsApp } from '../jobs/jobs.ts';
import type { TargetHold } from '../target-ops/ops.ts';
import type { ConnectionApp } from './connection-state.ts';
import { targetLabel, type TargetApp, type TargetBinding } from './target.ts';

/** Why the target takes no MIDI now; '' when it does. The list is the same for every target. */
export function midiOffReason(state: {
  /** The target's name; undefined: no target. */
  name: string | undefined;
  switching: boolean;
  /** What the target itself is doing (`RunOps.hold`). */
  hold: TargetHold | undefined;
  /** The job that has the target to itself: a transfer, a flash, a backup. */
  job: string | undefined;
  connected: boolean;
}): string {
  const { name, switching, hold, job, connected } = state;
  if (switching) return 'The target is switching.';
  if (name === undefined) return 'No target is selected.';
  if (hold?.kind === 'starting') return `${name} is starting.`;
  const running = job ?? (hold?.kind === 'busy' ? hold.label : undefined);
  if (running !== undefined) return `${running} is running. MIDI starts again when it ends.`;
  if (hold?.kind === 'stopped' || !connected) return `${name} is not connected.`;
  if (hold?.kind === 'paused') return `${name} is paused.`;
  return '';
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
  target: Pick<TargetApp, 'target' | 'switching' | 'bindSession'>;
  jobs: Pick<JobsApp, 'jobs'>;
  connection: Pick<ConnectionApp, 'connection'>;
  hold: Accessor<TargetHold | undefined>;
}) {
  const { target, switching, bindSession } = options.target;
  const port = createMemo(() => {
    const t = target();
    return t.kind === 'midi' ? t.port : undefined;
  });
  const name = createMemo(() => (target().kind === 'none' ? undefined : targetLabel(target())));
  const off = createMemo(() =>
    midiOffReason({
      name: name(),
      switching: switching(),
      hold: options.hold(),
      job: options.jobs.jobs().list.find((job) => job.group === 'target')?.label,
      connected: options.connection.connection().state !== 'disconnected',
    }),
  );

  let link: Link | undefined;
  let releasing = Promise.resolve();

  /**
   * End what sounds, on the connection it was sent on, and let go of it: nothing of it is sent again. The note offs leave at once where the
   * session is open. A connection that is gone takes none, which is no error. Safe to repeat.
   */
  function release(): Promise<void> {
    const old = link;
    if (!old) return releasing;
    link = undefined;
    old.forget();
    if (old.session && old.ends.size) releasing = old.session.sendMidi([...old.ends.values()]).catch(() => {});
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
  onCleanup(() => void release());

  return {
    name,
    /** The MIDI port of the selected target, which the app has open for it. */
    port,
    off,
    release,
    /** Send `messages` to the selected target; false: it takes none now, and they are not kept. */
    async send(messages: readonly Uint8Array[]): Promise<boolean> {
      if (off()) return false;
      if (link && link.binding.target !== target()) void release();
      const mine = (link ??= open());
      try {
        mine.session ??= await mine.opening;
      } catch (error) {
        if (link === mine) void release();
        throw error;
      }
      if (link !== mine || off()) return false;
      for (const message of messages) {
        const change = sounding(message);
        if (!change) continue;
        const [key, end] = change;
        if (end) mine.ends.set(key, Uint8Array.from(end));
        else mine.ends.delete(key);
      }
      await mine.session.sendMidi(messages);
      return true;
    },
  };
}

export type TargetMidi = ReturnType<typeof createTargetMidi>;
