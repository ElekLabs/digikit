// The owner of the A/B playback of two sounds at one position: which of the two plays, where, and what failed.
import { createSignal } from 'solid-js';
import type { Speaker } from '@digi/workbench-core/ui/dsp-report/speaker.ts';
import type { Stereo } from '../../analyzer/frame';

type Side = 0 | 1;

/** The part of an audio element that the playback uses. */
export interface AbSound {
  play(): Promise<void>;
  pause(): void;
  load(): void;
  removeAttribute(name: string): void;
  currentTime: number;
  duration: number;
}

export function createAbPlayback(first: Side, position: (seconds: number) => void, speaker: Speaker) {
  const [active, setActive] = createSignal<Side>(first);
  const [time, setTime] = createSignal(0);
  const [playing, setPlaying] = createSignal(false);
  const [durations, setDurations] = createSignal<Stereo<number>>([0, 0]);
  const [failed, setFailed] = createSignal<Stereo<boolean>>([false, false]);
  const [error, setError] = createSignal('');
  const sounds: [AbSound?, AbSound?] = [];
  let revision = 0;

  const duration = () => durations()[active()];
  const place = (seconds: number) => {
    setTime(seconds);
    position(seconds);
  };
  function pause() {
    revision++;
    sounds[active()]?.pause();
    setPlaying(false);
  }
  async function play(sound: AbSound) {
    const request = ++revision;
    setError('');
    setPlaying(true);
    speaker.play(pause, 'takes');
    try {
      await sound.play();
    } catch {
      if (request !== revision) return;
      setPlaying(false);
      setError('The WAV could not be played.');
    }
  }

  return {
    active,
    time,
    playing,
    pause,
    duration,
    /** The length of a side; 0 while it is not known. */
    length: (side: Side) => durations()[side],
    failed: (side: Side) => failed()[side],
    error,
    attach: (side: Side, sound: AbSound) => {
      sounds[side] = sound;
    },
    /** Takes over the position of the side that played. */
    select(side: Side) {
      if (side === active()) return;
      const next = sounds[side];
      if (!next || !durations()[side]) return;
      const resume = playing();
      const seconds = sounds[active()]?.currentTime ?? time();
      pause();
      setError('');
      setActive(side);
      next.currentTime = Math.min(seconds, next.duration);
      place(next.currentTime);
      if (resume && seconds < next.duration) void play(next);
    },
    toggle() {
      const sound = sounds[active()];
      if (!sound || !duration()) return;
      if (playing()) return pause();
      if (sound.currentTime >= sound.duration) {
        sound.currentTime = 0;
        place(0);
      }
      void play(sound);
    },
    seek(seconds: number) {
      const sound = sounds[active()];
      if (sound) sound.currentTime = seconds;
      place(seconds);
    },
    loaded(side: Side, seconds: number) {
      if (!Number.isFinite(seconds) || seconds <= 0) return;
      setDurations(([a, b]) => (side === 0 ? [seconds, b] : [a, seconds]));
    },
    ticked(side: Side, seconds: number) {
      if (side === active()) place(seconds);
    },
    ended(side: Side) {
      if (side === active()) setPlaying(false);
    },
    broke(side: Side) {
      setFailed(([a, b]) => (side === 0 ? [true, b] : [a, true]));
      if (side === active()) pause();
    },
    release() {
      revision++;
      for (const sound of sounds) {
        if (!sound) continue;
        sound.pause();
        sound.removeAttribute('src');
        sound.load();
      }
    },
  };
}
