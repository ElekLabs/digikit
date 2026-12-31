import { For, Show, onCleanup, untrack } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import type { Speaker } from '@digi/workbench-core/ui/dsp-report/speaker.ts';
import type { Stereo } from '../../analyzer/frame';
import { createAbPlayback } from './ab-playback';

const sides = [0, 1] as const;

/** The A/B player of two sounds. */
export default function TakeCompare(props: {
  speaker: Speaker;
  urls: Stereo<string | undefined>;
  labels: Stereo<string>;
  position(seconds: number): void;
}) {
  const playback = createAbPlayback(
    untrack(() => (props.urls[0] ? 0 : 1)),
    (seconds) => props.position(seconds),
    untrack(() => props.speaker),
  );
  onCleanup(playback.release);
  const playable = () => !!playback.duration() && !playback.failed(playback.active());

  return (
    <Show when={props.urls.some(Boolean)}>
      <div class="dsp-audio">
        <div class="dsp-actions" role="group" aria-label="A/B listening">
          <Button disabled={!playable()} onClick={() => playback.toggle()}>
            {playback.playing() ? 'Pause' : 'Play'}
          </Button>
          <For each={sides}>
            {(side) => (
              <>
                <Button
                  variant={playback.active() === side ? 'primary' : 'default'}
                  disabled={!playback.length(side) || playback.failed(side)}
                  aria-pressed={playback.active() === side}
                  onClick={() => playback.select(side)}
                >
                  {props.labels[side]}
                </Button>
                <Show when={props.urls[side]}>
                  {(url) => (
                    // oxlint-disable-next-line jsx-a11y/media-has-caption -- a rendered test signal to compare by ear: there is no speech to caption
                    <audio
                      ref={(element) => playback.attach(side, element)}
                      preload="metadata"
                      src={url()}
                      onLoadedMetadata={(event) => playback.loaded(side, event.currentTarget.duration)}
                      onTimeUpdate={(event) => playback.ticked(side, event.currentTarget.currentTime)}
                      onEnded={() => playback.ended(side)}
                      onError={() => playback.broke(side)}
                    />
                  )}
                </Show>
              </>
            )}
          </For>
        </div>
        <label class="dsp-playhead">
          <span>Position</span>
          <input
            type="range"
            min="0"
            max={playback.duration() || 1}
            step="0.01"
            value={playback.time()}
            aria-valuetext={`${playback.time().toFixed(2)} seconds`}
            disabled={!playable()}
            onInput={(event) => playback.seek(event.currentTarget.valueAsNumber)}
          />
          <span>
            {playback.time().toFixed(2)} / {playback.duration().toFixed(2)} s
          </span>
        </label>
        <For each={sides}>
          {(side) => (
            <Show when={playback.failed(side)}>
              <p role="status">{props.labels[side]} WAV could not be decoded.</p>
            </Show>
          )}
        </For>
        <Show when={playback.error()}>{(error) => <p role="status">{error()}</p>}</Show>
      </div>
    </Show>
  );
}
