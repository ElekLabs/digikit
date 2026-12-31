import { Show, onCleanup } from 'solid-js';
import PlotView from './PlotView.tsx';
import SoundButtons from './SoundButtons.tsx';
import { limitText, type Outcome, type Plot, type Report } from './result.ts';
import type { SoundPlayer } from './sound-player.ts';

/** One failure: its value and limit, its sounds and its curves. */
export default function FailureDetail(props: { report: Report; outcome: Outcome; player: SoundPlayer }) {
  const plot = () => (props.outcome.plot ? props.report.plots[props.outcome.plot] : undefined);
  const reference = () =>
    props.outcome.expectation && !props.outcome.noReference
      ? props.report.reference[props.outcome.expectation]
      : undefined;
  /** Where the sound that plays is, in seconds of the plot. */
  const cursor = (shown: Plot) => {
    const now = props.player.playing();
    return now && shown.players.includes(now.sound) ? shown.excerpt[0] + now.seconds : undefined;
  };
  return (
    <div class="dr-detail">
      <div class="dr-detail-head">
        <p>
          <strong class="dr-fail">
            ✕ {props.outcome.check}: {props.outcome.value}, {limitText(props.outcome)}
          </strong>
          <span>{[props.outcome.knob, props.outcome.detail].filter(Boolean).join(' · ')}</span>
        </p>
        <Show when={plot()} keyed>
          {(shown) => {
            onCleanup(() => props.player.stopAny(shown.players));
            return <SoundButtons sounds={shown.players} player={props.player} />;
          }}
        </Show>
      </div>
      <Show when={plot()} keyed fallback={<p>No plot.</p>}>
        {(shown) => <PlotView plot={shown} reference={reference()} cursor={cursor(shown)} />}
      </Show>
    </div>
  );
}
