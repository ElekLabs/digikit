// The signal path: the tracks, and the chosen track's way in columns that run down. It draws and reports clicks.
// The picture is one stop for Tab; arrows move between the boxes, Enter opens one, Escape closes its page.
import { For, Show, createMemo, type JSX } from 'solid-js';
import type { Exploration } from '../exploration';
import { isDirection, neighbour } from '../neighbour';
import PathBox from './PathBox';
import PathLines from './PathLines';
import PathLoad from './PathLoad';
import TrackList from './TrackList';
import './path.css';

export default function PathView(props: { exploration: Exploration }): JSX.Element {
  let picture!: HTMLDivElement;
  const model = () => props.exploration.path;
  const selected = () => {
    const item = props.exploration.item();
    return item?.kind === 'stage' ? item.id : undefined;
  };
  /** The one box that Tab reaches: the selected one, else the first. */
  const stop = createMemo(() => {
    const ids = model()
      .path()
      ?.columns.flatMap((column) => column.steps.map((step) => step.node.id));
    return ids?.find((id) => id === selected()) ?? ids?.[0];
  });
  const analog = () =>
    model().tracks()[model().chosen()]?.kind === 'analog' || !!model().node(selected() ?? '')?.analog;
  const valueOf = (id: string) => {
    const costs = model().costs();
    if (!costs) return;
    return costs.boxes.get(id) ?? 'none';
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

  return (
    <Show when={model().path()} fallback={<p class="explore-note">No signal path for this release.</p>}>
      {(path) => (
        <div class="path-frame">
          <div class="path-view">
            <TrackList path={model()} />
            <div class="path-main">
              <PathLoad path={model()} analog={analog()} />
              {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- keys of the focused box bubble here */}
              <div class="path-picture" ref={picture} onKeyDown={onKeyDown}>
                <For each={path().columns}>
                  {(column) => (
                    <section class={`path-column ${column.id}`} aria-label={column.title}>
                      <h3>{column.title}</h3>
                      <ol>
                        <For each={column.steps}>
                          {(step, at) => (
                            <li data-next={step.next && (step.next.proof === 'none' ? 'dashed' : 'solid')}>
                              {/* the analog effects stand together under one name */}
                              <Show
                                when={column.id === 'sends' && step.node.analog && !column.steps[at() - 1]?.node.analog}
                              >
                                <h4>Analog FX block</h4>
                              </Show>
                              <PathBox
                                step={step}
                                value={valueOf(step.node.id)}
                                modules={model().modulesAt(step.node.site)}
                                orAfter={step.node.orAfter && model().node(step.node.orAfter)?.name}
                                selected={selected() === step.node.id}
                                tabbable={stop() === step.node.id}
                                open={() => props.exploration.open({ kind: 'stage', id: step.node.id })}
                              />
                            </li>
                          )}
                        </For>
                      </ol>
                    </section>
                  )}
                </For>
                <PathLines picture={() => picture} edges={path().across} />
              </div>
            </div>
          </div>
        </div>
      )}
    </Show>
  );
}
