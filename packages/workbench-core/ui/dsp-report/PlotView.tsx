// The lanes of one plot on one time axis, as SVG: the same drawing in the Workbench and in the exported page.
import { For, Show } from 'solid-js';
import type { Plot } from './result.ts';

const WIDTH = 1000;
const HEIGHT = 80;

/** A line through `values`, one for each bin, from `low` at the bottom to `high` at the top. */
function line(values: number[], low: number, high: number) {
  const step = WIDTH / Math.max(1, values.length - 1);
  return values
    .map((value, i) => {
      const at = Math.min(1, Math.max(0, (value - low) / (high - low || 1)));
      return `${(i * step).toFixed(1)},${(HEIGHT - at * HEIGHT).toFixed(1)}`;
    })
    .join(' ');
}

/** One vertical stroke for each bin, from its lowest to its highest sample. */
function envelope({ lo, hi }: Plot['output']) {
  const scale = HEIGHT / 2 / Math.max(1e-6, ...lo.map(Math.abs), ...hi.map(Math.abs));
  const step = WIDTH / Math.max(1, lo.length);
  return lo
    .map((low, i) => {
      const x = ((i + 0.5) * step).toFixed(1);
      return `M${x} ${(HEIGHT / 2 - hi[i]! * scale).toFixed(1)}V${(HEIGHT / 2 - low * scale + 0.6).toFixed(1)}`;
    })
    .join('');
}

function dbRange(levels: NonNullable<Plot['levels']>, reference: number | null | undefined) {
  const found = [...levels.db, levels.limitDb, reference ?? levels.limitDb];
  const high = Math.max(...found) + 6;
  return { low: Math.max(high - 100, Math.min(...found)), high };
}

export default function PlotView(props: {
  plot: Plot;
  /** The stock worst value, a second line in the levels lane. */
  reference?: number | null;
  /** Where the player is, in seconds. */
  cursor?: number;
}) {
  const x = (seconds: number) => (seconds / (props.plot.seconds || 1)) * WIDTH;
  const range = () => dbRange(props.plot.levels!, props.reference);
  const y = (db: number) => {
    const { low, high } = range();
    return HEIGHT - ((db - low) / (high - low)) * HEIGHT;
  };
  const Lane = (lane: { label: string; children: import('solid-js').JSX.Element }) => (
    <div class="dr-lane">
      <span class="dr-lane-label">{lane.label}</span>
      <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} preserveAspectRatio="none" role="img" aria-label={lane.label}>
        <For each={props.plot.marks}>
          {([from, to]) => (
            <rect class="dr-mark" x={x(from)} y="0" width={Math.max(2, x(to) - x(from))} height={HEIGHT} />
          )}
        </For>
        {lane.children}
        <Show when={props.cursor !== undefined}>
          <line class="dr-cursor" x1={x(props.cursor!)} x2={x(props.cursor!)} y1="0" y2={HEIGHT} />
        </Show>
      </svg>
    </div>
  );
  return (
    <div class="dr-plot">
      <Show when={props.plot.knob}>
        {(knob) => (
          <Lane label="Knob">
            <polyline class="dr-knob" points={line(knob(), 0, 1)} />
          </Lane>
        )}
      </Show>
      <Lane label="Output">
        <path class="dr-output" d={envelope(props.plot.output)} />
      </Lane>
      <Show when={props.plot.levels}>
        {(levels) => (
          <Lane label={levels().label}>
            <polyline class="dr-level-line" points={line(levels().db, range().low, range().high)} />
            <line class="dr-limit" x1="0" x2={WIDTH} y1={y(levels().limitDb)} y2={y(levels().limitDb)} />
            <Show when={props.reference}>
              {(value) => <line class="dr-reference" x1="0" x2={WIDTH} y1={y(value())} y2={y(value())} />}
            </Show>
          </Lane>
        )}
      </Show>
      <p class="dr-axis">
        <span>0 s</span>
        <Show when={props.plot.levels}>
          {(levels) => (
            <span>
              <i class="dr-key dr-limit-key" /> Limit {levels().limitDb} dB
              <Show when={props.reference}>
                {(value) => (
                  <>
                    {' '}
                    <i class="dr-key dr-reference-key" /> Elektron worst {Math.round(value())} dB
                  </>
                )}
              </Show>
            </span>
          )}
        </Show>
        <span>{props.plot.seconds.toFixed(1)} s</span>
      </p>
    </div>
  );
}
