// The signal path: the tracks, and the chosen track's way in columns that run down. It draws and reports clicks.
// The picture is one stop for Tab; arrows move between the boxes, Enter opens one, Escape closes its page.
import { For, Show, createMemo, type JSX } from 'solid-js';
import type { PathColumn, PathStep } from '@digi/workbench-core/path/columns.ts';
import type { Exploration } from '../exploration';
import { isDirection, neighbour } from '../neighbour';
import PathBox from './PathBox';
import PathLines, { type LineGroup } from './PathLines';
import PathLoad from './PathLoad';
import TrackList from './TrackList';
import './path.css';

export default function PathView(props: { exploration: Exploration }): JSX.Element {
  let picture!: HTMLDivElement;
  const model = () => props.exploration.path;
  /** The box of the path whose page is open. */
  const selected = createMemo(() => {
    const item = props.exploration.item();
    const id = item?.kind === 'stage' ? item.id : undefined;
    const columns = model().path()?.columns ?? [];
    return columns.some((column) => column.steps.some((step) => step.node.id === id)) ? id : undefined;
  });
  const touches = (edge: { from: string; to: string }) => edge.from === selected() || edge.to === selected();
  /** The selected box and those that it has an edge with. */
  const lit = createMemo(() => {
    if (!selected()) return;
    const edges = (model().path()?.edges ?? []).filter(touches);
    return new Set([selected()!, ...edges.flatMap((edge) => [edge.from, edge.to])]);
  });
  const dimmed = (id: string) => !!lit() && !lit()!.has(id);
  /** At rest one line stands for the edges of a frame; a selected box shows its own edges, each on its own. */
  const groups = createMemo((): LineGroup[] => {
    const path = model().path();
    if (!path) return [];
    if (!selected())
      return [
        { look: 'side', lines: path.lines.filter((line) => !line.main) },
        { look: 'main', lines: path.lines.filter((line) => line.main) },
      ];
    const beside = (edge: { from: string; to: string }) =>
      path.columns.some((column) => column.steps.some((s) => s.next?.from === edge.from && s.next.to === edge.to));
    return [
      { look: 'dim', lines: path.lines },
      { look: 'lit', lines: path.edges.filter((edge) => touches(edge) && !beside(edge)) },
    ];
  });
  /** The one box that Tab reaches: the selected one, else the first. */
  const stop = () => selected() ?? model().path()?.columns[0]?.steps[0]?.node.id;
  const valueOf = (id: string) => {
    const costs = model().costs();
    if (!costs) return;
    return costs.boxes.get(id) ?? 'none';
  };
  /** The steps of a column, those of a frame together. */
  const parts = (column: PathColumn) => {
    const frames = model().path()!.frames;
    const out: { frame?: (typeof frames)[number]; steps: PathStep[] }[] = [];
    for (const step of column.steps) {
      const frame = frames.find((candidate) => candidate.members.includes(step.node.id));
      if (frame && out.at(-1)?.frame === frame) out.at(-1)!.steps.push(step);
      else out.push({ frame, steps: [step] });
    }
    return out;
  };
  function onKeyDown(event: KeyboardEvent) {
    if (event.key === 'Escape') props.exploration.close();
    if (!isDirection(event.key)) return;
    event.preventDefault();
    const boxes = [...picture.querySelectorAll<HTMLElement>('[data-node]')];
    const rects = boxes.map((box) => {
      const { x, y, width: w, height: h } = box.getBoundingClientRect();
      return { x, y, w, h };
    });
    boxes[neighbour(rects, boxes.indexOf(document.activeElement as HTMLElement), event.key)]?.focus();
  }
  const row = (step: PathStep) => (
    <li
      data-next={step.next && (step.next.proof === 'none' ? 'dashed' : 'solid')}
      classList={{ lit: !!step.next && touches(step.next), dim: !!selected() && !!step.next && !touches(step.next) }}
    >
      <PathBox
        step={step}
        value={valueOf(step.node.id)}
        modules={model().modulesAt(step.node.site)}
        orAfter={step.node.orAfter && model().node(step.node.orAfter)?.name}
        dim={dimmed(step.node.id)}
        selected={selected() === step.node.id}
        tabbable={stop() === step.node.id}
        open={() => props.exploration.open({ kind: 'stage', id: step.node.id })}
      />
    </li>
  );

  return (
    <Show when={model().path()} fallback={<p class="explore-note">No signal path for this release.</p>}>
      {(path) => (
        <div class="path-frame-size">
          <div class="path-view">
            <TrackList path={model()} />
            <div class="path-main">
              <PathLoad path={model()} />
              {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- keys of the focused box bubble here */}
              <div class="path-picture" ref={picture} onKeyDown={onKeyDown}>
                <For each={path().columns}>
                  {(column) => (
                    <section class={`path-column ${column.id}`} aria-label={column.title}>
                      <h3>{column.title}</h3>
                      <ol>
                        <For each={parts(column)}>
                          {(part) => (
                            <Show when={part.frame} fallback={row(part.steps[0]!)}>
                              {(frame) => (
                                <li class="path-group" data-frame={frame().id}>
                                  <Show when={frame().title}>
                                    <h4>{frame().title}</h4>
                                  </Show>
                                  <ol>
                                    <For each={part.steps}>{row}</For>
                                  </ol>
                                </li>
                              )}
                            </Show>
                          )}
                        </For>
                      </ol>
                    </section>
                  )}
                </For>
                <PathLines picture={() => picture} groups={groups()} />
              </div>
            </div>
          </div>
        </div>
      )}
    </Show>
  );
}
