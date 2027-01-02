// The lines between boxes and frames, drawn from where they are on screen.
import { For, createEffect, createSignal, on, onCleanup, onMount, type JSX } from 'solid-js';
import { routes, type Box } from '@digi/workbench-core/path/routes.ts';

/** Lines of one look: they are routed together. */
export interface LineGroup {
  look: 'main' | 'side' | 'dim' | 'lit';
  lines: readonly { from: string; to: string; proof: string }[];
}

export default function PathLines(props: { picture(): HTMLElement; groups: readonly LineGroup[] }): JSX.Element {
  const [drawn, setDrawn] = createSignal<{ d: string; look: string; unproven: boolean }[]>([]);
  /** Every box and frame on screen, by its id. */
  function boxes() {
    const origin = props.picture().getBoundingClientRect();
    const columns = [...props.picture().querySelectorAll('section')];
    return new Map(
      [...props.picture().querySelectorAll<HTMLElement>('[data-node], [data-frame]')].map((element): [string, Box] => {
        const { x, y, width: w, height: h } = element.getBoundingClientRect();
        const column = columns.indexOf(element.closest('section')!);
        return [element.dataset.node ?? element.dataset.frame!, { x: x - origin.x, y: y - origin.y, w, h, column }];
      }),
    );
  }
  function measure() {
    const at = boxes();
    setDrawn(
      props.groups.flatMap(({ look, lines }) =>
        routes(lines, at).flatMap((points, index) =>
          points.length ? [{ d: `M${points.join('L')}`, look, unproven: lines[index]!.proof === 'none' }] : [],
        ),
      ),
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
      () => props.groups,
      () => queueMicrotask(measure),
    ),
  );
  return (
    <svg class="path-lines" aria-hidden="true">
      <defs>
        <For each={['path-arrow', 'path-arrow-lit']}>
          {(id) => (
            <marker id={id} viewBox="0 0 8 8" refX="7" refY="4" markerWidth="6" markerHeight="6" orient="auto">
              <path d="M0 0L8 4L0 8z" />
            </marker>
          )}
        </For>
      </defs>
      <For each={drawn()}>
        {(line) => <path class={`path-line ${line.look}`} classList={{ unproven: line.unproven }} d={line.d} />}
      </For>
    </svg>
  );
}
