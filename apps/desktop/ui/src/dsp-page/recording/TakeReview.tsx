import { For, Show, Suspense, createSignal, lazy, onCleanup, untrack } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import { dbfs } from '@digi/signal';
import type { Speaker } from '@digi/workbench-core/ui/dsp-report/speaker.ts';
import { SPECTRUM_FLOOR } from '../../analyzer/frame';
import '../../analyzer/analyzer-panel.css';
import type { Take, TakeKind } from './takes';
import TakeCompare from './TakeCompare';

const AnalyzerPlot = lazy(() => import('../../analyzer/AnalyzerPlot'));
const labels = ['A · Dry', 'B · Wet'] as const;
const level = (value: number) => (value ? dbfs(value).toFixed(1) : '−∞');

/** The takes: their measures, the A/B player and the envelopes. */
export default function TakeReview(props: {
  speaker: Speaker;
  dry?: Take;
  wet?: Take;
  save(take: Take, kind: TakeKind): void;
}) {
  return (
    <Show when={props.dry ?? props.wet} keyed>
      {({ take }) => (
        <>
          <p>
            Send row {take.row} · Firmware {take.port} · ID {take.fw_id ?? 'unavailable'} · Image{' '}
            {take.image_id ?? 'unavailable'}
          </p>
          <dl class="dsp-sources">
            <For each={['dry', 'wet'] as const}>
              {(kind, index) => (
                <Show when={props[kind]} keyed>
                  {(taken) => (
                    <>
                      <dt>{labels[index()]}</dt>
                      <dd>
                        <TakeSummary taken={taken} save={() => props.save(taken, kind)} />
                      </dd>
                    </>
                  )}
                </Show>
              )}
            </For>
          </dl>
          <Show when={props.wet} keyed fallback={<Playback speaker={props.speaker} dry={props.dry} />}>
            {(wet) => <Playback speaker={props.speaker} dry={props.dry} wet={wet} />}
          </Show>
        </>
      )}
    </Show>
  );
}

function TakeSummary(props: { taken: Take; save(): void }) {
  const media = () => props.taken.media;
  return (
    <>
      {media().duration.toFixed(3)} s · Peak {level(media().peak)} dBFS · RMS {level(media().rms)} dBFS{' '}
      <Button onClick={() => props.save()}>Save WAV</Button>
      <details>
        <summary>Raw measurements</summary>
        {media().frames} frames at {props.taken.take.sampleRate} Hz · Linear peak {media().peak} · Linear RMS{' '}
        {media().rms}
      </details>
    </>
  );
}

/** Made again when the takes change: its addresses are of these two. */
function Playback(props: { speaker: Speaker; dry?: Take; wet?: Take }) {
  const objectUrl = (taken: Take | undefined) =>
    taken && URL.createObjectURL(new Blob([taken.media.wav], { type: 'audio/wav' }));
  const [dry, wet] = untrack(() => [objectUrl(props.dry), objectUrl(props.wet)] as const);
  onCleanup(() => {
    if (dry) URL.revokeObjectURL(dry);
    if (wet) URL.revokeObjectURL(wet);
  });
  const [position, setPosition] = createSignal(0);
  const [plotError, setPlotError] = createSignal(false);
  const frame = () => {
    const first = props.dry?.media.envelope;
    const second = props.wet?.media.envelope;
    return first && second
      ? { traces: [first, second] as const, duration: Math.max(first.duration, second.duration) }
      : undefined;
  };
  return (
    <>
      <TakeCompare speaker={props.speaker} urls={[dry, wet]} labels={labels} position={setPosition} />
      <Show when={frame()?.traces.some((trace) => trace.levels.length) && frame()} keyed>
        {(shown) => (
          <figure class="dsp-envelope">
            <figcaption>Stereo RMS envelope · dBFS</figcaption>
            <Show when={!plotError()} fallback={<p role="status">Interactive plot unavailable.</p>}>
              <div class="analyzer-chart" aria-hidden="true">
                <div class="analyzer-axis-y">
                  <span>0</span>
                  <span>{SPECTRUM_FLOOR / 2}</span>
                  <span>{SPECTRUM_FLOOR}</span>
                </div>
                <div class="analyzer-plot">
                  <Suspense>
                    <AnalyzerPlot
                      mode="Envelope"
                      frame={shown}
                      cursor={Math.min(position() / shown.duration, 1)}
                      unavailable={() => setPlotError(true)}
                    />
                  </Suspense>
                </div>
                <div class="analyzer-axis-x">
                  <span>0</span>
                  <span>{(shown.duration / 2).toFixed(2)}</span>
                  <span>{shown.duration.toFixed(2)} s</span>
                </div>
              </div>
              <ul class="dsp-legend">
                <li>
                  <strong class="analyzer-left">A</strong> · Dry
                </li>
                <li>
                  <strong class="analyzer-right">B</strong> · Wet
                </li>
              </ul>
            </Show>
          </figure>
        )}
      </Show>
    </>
  );
}
