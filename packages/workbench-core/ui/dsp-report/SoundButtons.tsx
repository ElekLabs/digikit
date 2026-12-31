import { For, Show } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import type { Sound } from './result.ts';
import type { SoundPlayer } from './sound-player.ts';

/** One button for each sound of a failure: play, or stop the one that plays. */
export default function SoundButtons(props: { sounds: Sound[]; player: SoundPlayer }) {
  const failed = () => props.sounds.find((sound) => sound === props.player.failed());
  return (
    <div class="dr-sounds" role="group" aria-label="Sounds">
      <For each={props.sounds}>
        {(sound) => {
          const on = () => props.player.playing()?.sound === sound;
          return (
            <Button class="dr-sound" aria-pressed={on()} title={sound.note} onClick={() => props.player.toggle(sound)}>
              <span aria-hidden="true">{on() ? '■' : '▶'}</span> {sound.label}
            </Button>
          );
        }}
      </For>
      <Show when={failed()}>
        {(sound) => (
          <p class="dr-fail" role="alert">
            {sound().label} did not play.
          </p>
        )}
      </Show>
    </div>
  );
}
