// The lines of the picture, as they were placed.
import { For, type JSX } from 'solid-js';
import type { Picture } from '@digi/workbench-core/path/picture.ts';

export type Line = Picture['lines'][number];

export default function PathLines(props: { lines: readonly Line[]; lit?: ReadonlySet<Line> }): JSX.Element {
  // the lit lines last, and then the main way: what is drawn later lies on top
  const rank = (line: Line) => (props.lit?.has(line) ? 2 : line.main ? 1 : 0);
  return (
    <svg class="path-lines" aria-hidden="true">
      <defs>
        <For each={['path-arrow', 'path-arrow-lit']}>
          {(id) => (
            <marker
              id={id}
              viewBox="0 0 8 8"
              refX="7"
              refY="4"
              markerWidth="8"
              markerHeight="8"
              orient="auto"
              markerUnits="userSpaceOnUse"
            >
              <path d="M0 0L8 4L0 8z" />
            </marker>
          )}
        </For>
      </defs>
      <For each={props.lines.toSorted((a, b) => rank(a) - rank(b))}>
        {(line) => (
          <path
            class="path-line"
            classList={{
              main: line.main,
              lit: !!props.lit?.has(line),
              dim: !!props.lit && !props.lit.has(line),
              unproven: line.edges.some((edge) => edge.proof === 'none'),
            }}
            data-line={`${line.from} ${line.to}`}
            d={`M${line.points.join('L')}`}
          />
        )}
      </For>
    </svg>
  );
}
