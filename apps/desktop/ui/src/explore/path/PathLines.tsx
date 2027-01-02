// The lines between boxes that are not next to each other in a column, drawn from where the boxes are on screen.
import { For, createEffect, createSignal, on, onCleanup, onMount, type JSX } from 'solid-js';
import type { Path } from '@digi/workbench-core/path/columns.ts';
import { ENTER, lineRoute } from './line-route';

export default function PathLines(props: { picture(): HTMLElement; edges: Path['across'] }): JSX.Element {
  const [lines, setLines] = createSignal<{ d: string; unproven: boolean }[]>([]);
  function measure() {
    const origin = props.picture().getBoundingClientRect();
    const rects = new Map(
      [...props.picture().querySelectorAll<HTMLElement>('[data-node]')].map((box) => {
        const { x, y, width: w, height: h } = box.getBoundingClientRect();
        return [box.dataset.node!, { x: x - origin.x, y: y - origin.y, w, h }];
      }),
    );
    // the height of the first row, which the sends leave free
    const passing = Math.min(...[...rects.values()].map((rect) => rect.y + rect.h * ENTER));
    setLines(
      props.edges.flatMap((edge) => {
        const from = rects.get(edge.from);
        const to = rects.get(edge.to);
        return from && to ? [{ d: lineRoute(from, to, edge.risers, passing), unproven: edge.proof === 'none' }] : [];
      }),
    );
  }
  onMount(() => {
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(() => measure());
    observer.observe(props.picture());
    onCleanup(() => observer.disconnect());
  });
  // after the boxes of the new track are in the page
  createEffect(
    on(
      () => props.edges,
      () => queueMicrotask(measure),
    ),
  );
  return (
    <svg class="path-lines" aria-hidden="true">
      <defs>
        <marker id="path-arrow" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="6" markerHeight="6" orient="auto">
          <path d="M0 0L8 4L0 8z" />
        </marker>
      </defs>
      <For each={lines()}>
        {(line) => <path class="path-line" classList={{ unproven: line.unproven }} d={line.d} />}
      </For>
    </svg>
  );
}
