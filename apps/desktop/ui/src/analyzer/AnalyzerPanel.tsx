import { For, Show, Suspense, createEffect, createMemo, createSignal, lazy, on } from 'solid-js';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import { dbfs, frequencyAt } from '@digi/signal';
import type { AnalyzerMode } from './AnalyzerPlot';
import { FFT_SIZE, MIN_PITCH_CYCLES, SPECTRUM_FLOOR, type AnalyzerResult } from './frame';
import type { AnalyzerFeed } from './analyzer-feed';
import './analyzer-panel.css';

const AnalyzerPlot = lazy(() => import('./AnalyzerPlot'));
const CHANNELS = [0, 1] as const;

function formatDb(value: number) {
  return value === -Infinity ? '−∞' : value.toFixed(1);
}

function formatHz(value: number) {
  return value >= 1000 ? `${(value / 1000).toFixed(2)} kHz` : `${value.toFixed(1)} Hz`;
}

/** One view of the shared analyzer feed (analyzer-feed.ts): the Scope or the Spectrum. What it keeps itself is the frozen plot and the cursor. */
export default function AnalyzerPanel(props: { feed: AnalyzerFeed; mode: AnalyzerMode; target: Target }) {
  const { feed } = props;
  const mode = () => props.mode;
  const status = feed.status;
  const live = feed.live;
  const [frozen, setFrozen] = createSignal<AnalyzerResult | null>(null);
  const [cursor, setCursor] = createSignal<number | null>(null);
  const [renderError, setRenderError] = createSignal('');
  // a cleared display (another source, no audio) takes the frozen plot and the cursor with it
  createEffect(
    on(
      feed.clears,
      () => {
        setFrozen(null);
        setCursor(null);
      },
      { defer: true },
    ),
  );

  const result = () => frozen() ?? live();
  const frame = () => result()?.frame;
  const traces = () => (mode() === 'Scope' ? frame()?.scope : frame()?.spectrum);
  const cursorReadout = createMemo(() => {
    const data = traces();
    const current = frame();
    const at = cursor();
    if (!data || !current || at === null) return '';
    const [leftData, rightData] = data;
    const index = Math.round(at * (leftData.length - 1));
    const left = leftData[index];
    const right = rightData[index];
    // a cursor outside the plotted samples (an empty plot, a stale position) reads nothing
    if (left === undefined || right === undefined) return '';
    if (mode() === 'Scope') {
      const ms = (index * 1000) / current.rate;
      return `${ms.toFixed(2)} ms · L ${left.toFixed(3)} FS · R ${right.toFixed(3)} FS`;
    }
    const frequency = frequencyAt(index / (leftData.length - 1), current.rate);
    const level = (sample: number) => (sample <= SPECTRUM_FLOOR ? `≤ ${SPECTRUM_FLOOR}` : formatDb(sample));
    return `${formatHz(frequency)} · L ${level(left)} dBFS · R ${level(right)} dBFS`;
  });

  const activity = () => {
    const current = status();
    if (props.target.kind === 'none') return 'Select an emulator or USB device to analyze audio.';
    if (current.kind === 'error') return `Audio unavailable · ${current.message}`;
    if (current.kind === 'waiting')
      return props.target.kind === 'midi' ? 'No USB audio samples' : 'No emulator audio samples';
    if (current.kind === 'pending') return 'Waiting for audio samples…';
    if (frozen()) return 'Plot frozen · meters live';
    return props.target.kind === 'midi' ? 'Live USB audio' : 'Live emulator audio';
  };
  const scale = createMemo(() => {
    const current = frame();
    if (mode() === 'Scope') {
      const length = current ? ((current.scope[0].length - 1) * 1000) / current.rate : 10;
      return ['0', `${(length / 2).toFixed(1)} ms`, `${length.toFixed(1)} ms`];
    }
    if (!current) return ['20 Hz', '', ''];
    return [formatHz(20), formatHz(frequencyAt(0.5, current.rate)), formatHz(current.rate / 2)];
  });
  const pitchHint = () => {
    const current = frame();
    return current
      ? `Estimated fundamental · reliable tonal signals above ${formatHz((MIN_PITCH_CYCLES * current.rate) / FFT_SIZE)}`
      : 'Estimated fundamental · requires a strong tonal signal';
  };

  return (
    <section class="analyzer-panel" aria-label="Audio analyzer">
      <div class="analyzer-controls">
        <Show
          when={mode() === 'Scope'}
          fallback={
            <button
              type="button"
              aria-pressed={feed.hold()}
              onClick={() => {
                feed.setHold(!feed.hold());
                feed.restartHold();
              }}
            >
              Peak hold
            </button>
          }
        >
          <button type="button" aria-pressed={feed.trigger()} onClick={() => feed.setTrigger(!feed.trigger())}>
            Rising trigger
          </button>
        </Show>
        <button
          type="button"
          aria-pressed={!!frozen()}
          disabled={!frame()}
          onClick={() => setFrozen(frozen() ? null : live())}
        >
          Freeze
        </button>
        <span class="analyzer-status" role="status">
          {activity()}
        </span>
      </div>
      <div class="analyzer-body">
        <div class="analyzer-chart">
          <div class="analyzer-axis-y" aria-hidden="true">
            <For each={mode() === 'Scope' ? ['+1', '0 FS', '−1'] : ['0', '−50', '−100 dBFS']}>
              {(label) => <span>{label}</span>}
            </For>
          </div>
          <div
            class="analyzer-plot"
            onPointerDown={(event) => {
              if (!traces()) return;
              const bounds = event.currentTarget.getBoundingClientRect();
              setCursor(Math.max(0, Math.min(1, (event.clientX - bounds.left) / bounds.width)));
            }}
          >
            <Suspense fallback={<span class="analyzer-plot-status">Loading plot…</span>}>
              <AnalyzerPlot
                frame={frame() ?? null}
                mode={mode()}
                cursor={traces() ? cursor() : null}
                showHold={feed.hold() && result()?.holdRevision === feed.heldRevision()}
                unavailable={setRenderError}
              />
            </Suspense>
            <Show when={renderError()}>
              {(message) => (
                <span class="analyzer-plot-status" role="status" title={message()}>
                  Plot unavailable
                </span>
              )}
            </Show>
          </div>
          <div class="analyzer-axis-x" aria-hidden="true">
            <For each={scale()}>{(label) => <span>{label}</span>}</For>
          </div>
          <div class="analyzer-cursor">
            <label>
              Cursor{' '}
              <input
                aria-label={`${mode()} cursor`}
                type="range"
                min="0"
                max="1000"
                value={(cursor() ?? 0) * 1000}
                disabled={!traces()}
                onInput={(event) => setCursor(event.currentTarget.valueAsNumber / 1000)}
              />
            </label>
            <output>{cursorReadout() || '—'}</output>
            <Show when={mode() === 'Scope' && feed.trigger() && frame()}>
              <span class="analyzer-trigger-status">{frame()?.triggered ? 'Triggered' : 'Free-running'}</span>
            </Show>
          </div>
        </div>
        <table class="analyzer-meters">
          <caption class="analyzer-visually-hidden">Stereo measurements</caption>
          <thead>
            <tr>
              <th aria-label="Channel" />
              <th scope="col">Peak</th>
              <th scope="col">RMS</th>
              <th scope="col" title={pitchHint()}>
                F₀
              </th>
            </tr>
          </thead>
          <tbody>
            <For each={CHANNELS}>
              {(channel) => {
                const meter = () => live()?.frame.meters[channel];
                const pitch = () => frame()?.fundamental[channel];
                return (
                  <tr>
                    <th scope="row" class={channel === 0 ? 'analyzer-left' : 'analyzer-right'}>
                      {channel === 0 ? 'L' : 'R'}
                    </th>
                    <td
                      classList={{ 'analyzer-clipped': !!meter()?.clipped }}
                      title={meter()?.clipped ? 'Clipping' : undefined}
                    >
                      {meter() ? `${formatDb(dbfs(meter()!.peak))} dBFS` : '—'}
                      <Show when={meter()?.clipped}>
                        <span class="analyzer-visually-hidden"> clipping</span>
                      </Show>
                    </td>
                    <td>{meter() ? `${formatDb(dbfs(meter()!.rms))} dBFS` : '—'}</td>
                    <td>{pitch() == null ? '—' : formatHz(pitch()!)}</td>
                  </tr>
                );
              }}
            </For>
          </tbody>
        </table>
      </div>
    </section>
  );
}
