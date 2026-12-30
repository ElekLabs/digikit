import { For, Show, createSignal, onCleanup } from 'solid-js';
import PlotView from './PlotView.tsx';
import { limitText, type Outcome, type Report } from './result.ts';
import { embeddedSound, type SoundSource } from './sound-source.ts';

/** One failure: its numbers, plot and sounds. */
export default function FailureDetail(props: {
  report: Report;
  outcome: Outcome;
  /** Where a player takes its sound from; the embedded data without it. */
  sound?: SoundSource;
}) {
  const [cursor, setCursor] = createSignal<number>();
  const plot = () => (props.outcome.plot ? props.report.plots[props.outcome.plot] : undefined);
  const reference = () =>
    props.outcome.expectation && !props.outcome.noReference
      ? props.report.reference[props.outcome.expectation]
      : undefined;
  return (
    <div class="dr-detail">
      <p class="dr-detail-head">
        <strong class="dr-fail">
          ✕ {props.outcome.check}: {props.outcome.value}, {limitText(props.outcome)}
        </strong>
        <span>{[props.outcome.knob, props.outcome.detail].filter(Boolean).join(' · ')}</span>
      </p>
      <Show when={plot()} keyed fallback={<p>No plot for this failure.</p>}>
        {(shown) => (
          <>
            <div class="dr-players">
              <For each={shown.players}>
                {(player) => {
                  const held = (props.sound ?? embeddedSound)(player.src);
                  onCleanup(held.release);
                  return (
                    <figure>
                      <figcaption>{player.label}</figcaption>
                      <audio
                        controls
                        preload="metadata"
                        src={held.url}
                        onTimeUpdate={(event) => setCursor(shown.excerpt[0] + event.currentTarget.currentTime)}
                        onEnded={() => setCursor(undefined)}
                      >
                        <track kind="captions" />
                      </audio>
                    </figure>
                  );
                }}
              </For>
            </div>
            <PlotView plot={shown} reference={reference()} cursor={cursor()} />
          </>
        )}
      </Show>
    </div>
  );
}
