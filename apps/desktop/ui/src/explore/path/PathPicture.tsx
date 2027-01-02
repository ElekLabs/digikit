// The picture of one track's way: boxes, frames and lines at their places. Selecting moves nothing: it lights
// what the box is connected with. One stop for Tab; arrows move between the boxes, Enter opens one, Escape
// closes its page.
import { For, Show, createEffect, createMemo, type JSX } from 'solid-js';
import { GROUPS } from '@digi/workbench-core/path/frames.ts';
import { litBy } from '@digi/workbench-core/path/lit.ts';
import type { Picture } from '@digi/workbench-core/path/picture.ts';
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
  /** The box of the picture whose page is open. */
  const selected = createMemo(() => {
    const item = props.exploration.item();
    const id = item?.kind === 'stage' ? item.id : undefined;
    return props.picture.boxes.some((box) => box.node.id === id) ? id : undefined;
  });
  const lit = createMemo(() => (selected() ? litBy(props.picture.lines, selected()!) : undefined));
  /** The one box that Tab reaches: the selected one, else the first. */
  const stop = () => selected() ?? props.picture.boxes[0]?.node.id;
  const boxes = () => [...element.querySelectorAll<HTMLElement>('[data-node]')];

  createEffect(() => {
    const id = selected();
    if (!id) return;
    queueMicrotask(() =>
      boxes()
        .find((box) => box.dataset.node === id)
        ?.scrollIntoView({ block: 'nearest', inline: 'nearest' }),
    );
  });
  function onKeyDown(event: KeyboardEvent) {
    if (event.key === 'Escape') props.exploration.close();
    if (!isDirection(event.key)) return;
    event.preventDefault();
    const all = boxes();
    const rects = props.picture.boxes.map(({ at: [x, y, w, h] }) => ({ x, y, w, h }));
    all[neighbour(rects, all.indexOf(document.activeElement as HTMLElement), event.key)]?.focus();
  }

  return (
    // oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- keys of the focused box bubble here
    <div
      class="path-picture"
      ref={element}
      style={{ width: `${props.picture.width}px`, height: `${props.picture.height}px` }}
      onKeyDown={onKeyDown}
    >
      <For each={props.picture.frames}>
        {(frame) => (
          <div class="path-group" style={placed(frame.at)} data-frame={frame.id}>
            <Show when={frame.group}>
              {(group) => (
                <h3>
                  <Icon d={PATH_ICONS[group()]} width={NAV_STROKE} />
                  {GROUPS[group()]}
                </h3>
              )}
            </Show>
          </div>
        )}
      </For>
      <PathLines lines={props.picture.lines} lit={lit()?.lines} />
      <For each={props.picture.boxes}>
        {({ node, at, small }) => (
          <PathBox
            node={node}
            at={at}
            small={small}
            value={model().costs()?.boxes.get(node.id)}
            modules={model().modulesAt(node.site)}
            nameOf={(id) => model().node(id)?.name}
            dim={!!lit() && !lit()!.boxes.has(node.id)}
            selected={selected() === node.id}
            tabbable={stop() === node.id}
            open={() => props.exploration.open({ kind: 'stage', id: node.id })}
          />
        )}
      </For>
    </div>
  );
}
