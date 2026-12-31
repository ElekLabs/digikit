// The owner of what is heard: at most one sound of a result plays, and a second press stops it.
import { createSignal } from 'solid-js';
import type { Sound } from './result.ts';
import { createSpeaker, type Speaker } from './speaker.ts';
import { embeddedSound, type SoundSource } from './sound-source.ts';

/** The part of an audio element that the player uses. */
export interface Audio {
  play(): Promise<void>;
  pause(): void;
  currentTime: number;
  ontimeupdate: ((event: Event) => unknown) | null;
  onended: ((event: Event) => unknown) | null;
}

export function createSoundPlayer(
  source: SoundSource = embeddedSound,
  open: (url: string) => Audio = (url) => new window.Audio(url),
  speaker: Speaker = createSpeaker(),
) {
  const [playing, setPlaying] = createSignal<{ sound: Sound; seconds: number }>();
  const [failed, setFailed] = createSignal<Sound>();
  let held: { audio: Audio; release(): void } | undefined;

  function stop() {
    if (held) {
      held.audio.ontimeupdate = held.audio.onended = null;
      held.audio.pause();
      held.release();
      held = undefined;
    }
    setPlaying(undefined);
  }

  function play(sound: Sound) {
    stop();
    setFailed(undefined);
    const taken = source(sound.src);
    const audio = open(taken.url);
    held = { audio, release: taken.release };
    audio.ontimeupdate = () => setPlaying({ sound, seconds: audio.currentTime });
    audio.onended = stop;
    setPlaying({ sound, seconds: 0 });
    speaker.play(stop);
    audio.play().catch(() => {
      // a sound that was stopped meanwhile did not fail
      if (held?.audio !== audio) return;
      stop();
      setFailed(sound);
    });
  }

  return {
    playing,
    /** The sound that could not be played. */
    failed,
    stop,
    toggle(sound: Sound) {
      if (playing()?.sound === sound) stop();
      else play(sound);
    },
    /** Stops when one of these sounds plays: they go out of view. */
    stopAny(sounds: Sound[]) {
      const now = playing();
      if (now && sounds.includes(now.sound)) stop();
    },
  };
}

export type SoundPlayer = ReturnType<typeof createSoundPlayer>;
