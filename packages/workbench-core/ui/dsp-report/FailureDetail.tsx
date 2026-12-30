import { For, Show, createSignal } from 'solid-js';
import PlotView from './PlotView.tsx';
import { limitText, type Outcome, type Report } from './result.ts';

/** One failure: its numbers, plot and sounds. */
export default function FailureDetail(props: { report: Report; outcome: Outcome }) {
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
      <Show when={plot()} fallback={<p>No plot for this failure.</p>}>
        {(shown) => (
          <>
            <PlotView plot={shown()} reference={reference()} cursor={cursor()} />
            <div class="dr-players">
              <For each={shown().players}>
                {(player) => (
                  <figure>
                    <figcaption>{player.label}</figcaption>
                    <audio
                      controls
                      preload="none"
                      src={player.src}
                      onTimeUpdate={(event) => setCursor(shown().excerpt[0] + event.currentTarget.currentTime)}
                      onEnded={() => setCursor(undefined)}
                    >
                      <track kind="captions" />
                    </audio>
                  </figure>
                )}
              </For>
            </div>
          </>
        )}
      </Show>
    </div>
  );
}
