// The picture of one track's way: boxes, frames and lines at their places. Selecting moves nothing: it lights
// what the box is connected with. One stop for Tab; arrows move between the boxes, Enter opens one, Escape
// closes its page.
import { For, Show, createEffect, createMemo, type JSX } from 'solid-js';
import { boxLoad } from '@digi/workbench-core/path/box-costs.ts';
import { GROUPS } from '@digi/workbench-core/path/frames.ts';
import { litBy } from '@digi/workbench-core/path/lit.ts';
import type { Box, Picture } from '@digi/workbench-core/path/picture.ts';
import { Icon, NAV_STROKE } from '../../icons';
import { PATH_ICONS } from '../../path-icons';
import type { Exploration } from '../exploration';
import { isDirection, neighbour } from '../neighbour';
import PathBox from './PathBox';
import PathLines from './PathLines';
import { placed } from './placed';

export default function PathPicture(props: { exploration: Exploration; picture: Picture }): JSX.Element {
  let element!: HTMLDivElement;
  const model = () => props.exploration.path;
  /** The box whose page is open. */
  const selected = createMemo(() => {
    const item = props.exploration.item();
    return item?.kind === 'stage' ? item.id : undefined;
  });
  const lit = createMemo(() => (selected() ? litBy(props.picture.lines, selected()!) : undefined));
  /** The one box that Tab reaches: the selected one, else the first. */
  const stop = () => selected() ?? props.picture.boxes[0]?.node.id;
  const boxOf = (id?: string) => element.querySelector<HTMLElement>(`[data-node="${id}"]`);

  createEffect(() => {
    const id = selected();
    if (!id) return;
    queueMicrotask(() => boxOf(id)?.scrollIntoView({ block: 'nearest', inline: 'nearest' }));
  });
  function onKeyDown(event: KeyboardEvent) {
    if (event.key === 'Escape') props.exploration.close();
    if (!isDirection(event.key)) return;
    event.preventDefault();
    const all = props.picture.boxes;
    const rects = all.map(({ at: [x, y, w, h] }) => ({ x, y, w, h }));
    const focused = (document.activeElement as HTMLElement).dataset.node;
    const from = all.findIndex((box) => box.node.id === focused);
    boxOf(all[neighbour(rects, from, event.key)]?.node.id)?.focus();
  }
  const box = ({ node, at, small }: Box) => (
    <PathBox
      node={node}
      at={at}
      small={small}
      load={model().costs() && boxLoad(model().costs()!, node.id)}
      modules={model().modulesAt(node.site)}
      nameOf={model().nameOf}
      dim={!!lit() && !lit()!.boxes.has(node.id)}
      selected={selected() === node.id}
      tabbable={stop() === node.id}
      open={() => props.exploration.open({ kind: 'stage', id: node.id })}
    />
  );

  return (
    // oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- keys of the focused box bubble here
    <div
      class="path-picture"
      ref={element}
      style={{ width: `${props.picture.width}px`, height: `${props.picture.height}px` }}
      onKeyDown={onKeyDown}
    >
      {/* behind the boxes, which come after it in reading order */}
      <PathLines lines={props.picture.lines} lit={lit()?.lines} />
      <For each={props.picture.parts}>
        {(part) =>
          part.frame ? (
            <div
              class="path-group"
              role="group"
              aria-label={part.frame.group && GROUPS[part.frame.group]}
              style={placed(part.frame.at)}
              data-frame={part.frame.id}
            >
              <Show when={part.frame.group}>
                {(group) => (
                  <h3>
                    <Icon d={PATH_ICONS[group()]} width={NAV_STROKE} />
                    {GROUPS[group()]}
                  </h3>
                )}
              </Show>
              <For each={part.boxes}>{box}</For>
            </div>
          ) : (
            box(part.box)
          )
        }
      </For>
    </div>
  );
}
