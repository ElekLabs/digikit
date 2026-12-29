// The code as a map, beside the list: blocks and tiles to click into, the parameter that lights them, and the
// page of what is selected. The arrows move over the map, Enter goes in and Escape out.
import {
  For,
  Show,
  createEffect,
  createMemo,
  createSignal,
  createUniqueId,
  onCleanup,
  onMount,
  untrack,
  type JSX,
} from 'solid-js';
import { errorText } from '@digi/error-text';
import { functionKey } from '@digi/workbench-core/function-id.ts';
import DetailPage from '../DetailPage';
import type { Exploration } from '../exploration';
import { processorName } from '../processor-name';
import RunningSwitches from '../live/RunningSwitches';
import RunningLine from '../live/RunningLine';
import { unmeasured } from './highlight';
import { createCodeMapView } from './code-map-view';
import { layoutTiles, type Picture, type Size } from './layout-tiles';
import { cursorItems, isDirection, neighbour } from './map-cursor';
import { crumbs, scopeOf, type MapTarget } from './map-focus';
import { dimmedBy, linksOf, type MapScene } from './map-scene';
import type { CodeMapView, CreateCodeMapView } from './map-view';
import './code-map.css';

const reducedMotion = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;

export default function MapPanel(props: { exploration: Exploration; createView?: CreateCodeMapView }): JSX.Element {
  const map = untrack(() => props.exploration.map);
  const help = createUniqueId();
  let surface!: HTMLDivElement;
  let view: CodeMapView | undefined;
  const [ready, setReady] = createSignal(false);
  const [size, setSize] = createSignal<Size>({ width: 0, height: 0 }, { equals: sameSize });
  const [drawError, setDrawError] = createSignal('');
  const [hovered, setHovered] = createSignal<{ target: MapTarget; x: number; y: number }>();
  const [cursor, setCursor] = createSignal(0);
  const [keyboard, setKeyboard] = createSignal(false);

  const running = untrack(() => props.exploration.running);
  /** What lights the map: what runs now while that is measured, else the chosen parameter. */
  const highlight = () => (running.shows() ? running.highlight() : map.highlight());
  const open = () => !!props.exploration.item();
  /** The size without the page beside it: opening the page squeezes the picture and moves no tile. */
  const fullSize = createMemo<Size>((last) => (open() && last.width ? last : size()), { width: 0, height: 0 });
  /** Changes when what fills the picture does. */
  const scope = createMemo(() => JSON.stringify(scopeOf(map.focus())));
  const picture = createMemo<Picture | undefined>(() => {
    const atlas = map.atlas();
    const { width, height } = fullSize();
    scope();
    if (!atlas || !width || !height) return;
    return layoutTiles(atlas, map.focus(), { width, height }, processorName);
  });
  const items = createMemo(() => {
    const drawn = picture();
    return drawn ? cursorItems(drawn, scopeOf(map.focus())) : [];
  });
  const at = () => Math.min(cursor(), Math.max(0, items().length - 1));
  const selected = createMemo(() => {
    const item = props.exploration.item();
    const release = map.atlas()?.release;
    return item?.kind === 'function' && release
      ? functionKey({ release, cpu: item.cpu, entry: item.entry })
      : undefined;
  });
  const dim = createMemo(() =>
    dimmedBy({ cpu: props.exploration.cpu(), namedOnly: props.exploration.namedOnly(), matches: map.matches() }),
  );
  const scene = createMemo<MapScene | undefined>(() => {
    const drawn = picture();
    const atlas = map.atlas();
    if (!drawn || !atlas) return;
    const key = selected();
    return {
      picture: drawn,
      dim: dim(),
      highlight: highlight(),
      replay: map.replay(),
      selected: key ? drawn.tiles.find((tile) => tile.key === key) : undefined,
      links: key ? linksOf(atlas, drawn, key) : [],
      cursor: keyboard() ? items()[at()] : undefined,
      motion: !reducedMotion(),
    };
  });

  onMount(() => {
    view = (props.createView ?? createCodeMapView)(surface, {
      resized: setSize,
      picked: (target) => map.goInto(target),
      out: () => map.goOut(),
      hovered: setHovered,
      failed: setDrawError,
    });
    setReady(true);
    onCleanup(() => view?.destroy());
  });
  createEffect(() => {
    const next = scene();
    if (ready()) view!.show(next);
  });
  // the keyboard starts at the first item of a place
  createEffect(() => {
    scope();
    setCursor(0);
    setHovered(undefined);
  });

  function onKeyDown(event: KeyboardEvent) {
    if (event.defaultPrevented || event.ctrlKey || event.metaKey) return;
    const onMap = event.target === surface;
    if (event.key === 'Escape' || (event.altKey && event.key === 'ArrowLeft')) map.goOut();
    else if (!onMap || event.altKey) return;
    else if (isDirection(event.key)) setCursor(neighbour(items(), at(), event.key));
    else if (event.key === 'Enter') {
      const item = items()[at()];
      if (item) map.goInto(item.target);
    } else if (event.key === 'Backspace') map.goOut();
    else if (event.key === '+' || event.key === '=') view?.zoom(1.5);
    else if (event.key === '-') view?.zoom(1 / 1.5);
    else if (event.key === '0') view?.zoom(0);
    else return;
    event.preventDefault();
  }

  const way = createMemo(() => {
    const atlas = map.atlas();
    return atlas ? crumbs(map.focus(), atlas, processorName) : [];
  });
  /** What the keyboard is on, or why there is nothing to show. */
  const spoken = () => (keyboard() ? (items()[at()]?.label ?? '') : '');
  const waiting = () => {
    if (map.failure()) return errorText(map.failure());
    if (map.atlas()) return '';
    return map.loading() ? 'Drawing the map…' : 'No database of this release is ready.';
  };
  const tip = createMemo(() => {
    const found = hovered();
    const atlas = map.atlas();
    if (!found || !atlas) return;
    const { target } = found;
    if (target.kind === 'processor') return { ...found, title: processorName[target.cpu], detail: 'Click to go in' };
    if (target.kind === 'block') {
      const block = atlas.block(target.cpu, target.block);
      return block && { ...found, title: block.name, detail: `${block.functions.length} functions: click to go in` };
    }
    const light = highlight()?.lights.get(target.of.key);
    const note = unmeasured(highlight(), target.of.cpu) ? 'not measured' : light?.note;
    const block = atlas.block(target.of.cpu, target.of.block);
    return {
      ...found,
      title: target.of.fullTitle,
      detail: [`0x${target.of.entry.toString(16)}`, note, block && `in ${block.name}`].filter(Boolean).join(' · '),
    };
  });

  return (
    // oxlint-disable-next-line jsx-a11y/no-static-element-interactions -- Escape goes out from anywhere in the map and its page
    <div class="code-map" onKeyDown={onKeyDown}>
      <div class="code-map-bar">
        <button
          type="button"
          class="explore-chip"
          aria-label="Back out of the map"
          disabled={way().length < 2 && !open()}
          onClick={() => map.goOut()}
        >
          ←
        </button>
        <nav aria-label="Place on the map">
          <ol class="code-map-crumbs">
            <For each={way()}>
              {(crumb, i) => (
                <li>
                  <Show when={i() < way().length - 1} fallback={<span aria-current="location">{crumb.label}</span>}>
                    <button type="button" class="explore-link" onClick={() => map.goTo(crumb.focus)}>
                      {crumb.label}
                    </button>
                  </Show>
                </li>
              )}
            </For>
          </ol>
        </nav>
        <select
          class="code-map-parameter"
          aria-label="Parameter that lights the map"
          value={map.parameterId() ?? ''}
          disabled={running.shows()}
          title={running.shows() ? 'Switch Running now off to see what responds to a parameter' : undefined}
          onChange={(event) => map.chooseParameter(event.currentTarget.value || undefined)}
        >
          <option value="">No parameter</option>
          <For each={map.atlas()?.measured}>
            {(parameter) => (
              <option value={parameter.id} selected={parameter.id === map.parameterId()}>
                {parameter.page} · {parameter.name}
              </option>
            )}
          </For>
        </select>
        <button
          type="button"
          class="explore-chip"
          disabled={running.shows() || !map.highlight()?.lights.size}
          onClick={() => map.replayParameter()}
        >
          Turn the knob
        </button>
        <RunningSwitches running={running} />
        <Show when={highlight()}>
          {(shown) => (
            <ul class="code-map-legend" aria-label="Legend">
              <For each={Object.entries(shown().labels)}>{([kind, label]) => <li class={kind}>{label}</li>}</For>
              <li class="none">{shown().unlit}</li>
              <Show when={map.atlas()?.processors.some((processor) => unmeasured(shown(), processor.cpu))}>
                <li class="unmeasured">not measured</li>
              </Show>
            </ul>
          )}
        </Show>
      </div>
      <div class="code-map-body">
        <div class="code-map-stage">
          {/* a picture that the keyboard moves over: it has no elements of its own to focus */}
          <div
            ref={surface}
            class="code-map-surface"
            // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
            tabindex={0}
            role="application"
            aria-label="Code map"
            aria-describedby={help}
            onFocus={() => setKeyboard(true)}
            onBlur={() => setKeyboard(false)}
          />
          <span id={help} class="code-map-spoken">
            Arrows move, Enter goes in, Escape goes out, plus and minus zoom. The list shows the same functions.
          </span>
          <Show when={tip()}>
            {(shown) => (
              <div
                class="code-map-tip"
                style={{
                  left: `${Math.max(0, Math.min(shown().x + 14, size().width - 280))}px`,
                  top: `${shown().y + 16}px`,
                }}
              >
                {shown().title}
                <small>{shown().detail}</small>
              </div>
            )}
          </Show>
          <Show when={waiting() || drawError()}>
            <p class="code-map-status" role="status">
              {waiting() || `The map cannot be drawn: ${drawError()}. The list still works.`}
            </p>
          </Show>
        </div>
        <Show when={open()}>
          <article class="explore-page code-map-page" aria-label="Details">
            <button type="button" class="code-map-close" aria-label="Close details" onClick={() => map.goOut()}>
              ✕
            </button>
            <DetailPage exploration={props.exploration} />
          </article>
        </Show>
      </div>
      <p class="code-map-footer">
        <span>
          <RunningLine exploration={props.exploration} otherwise={running.shows() ? '' : map.highlight()?.summary} />
        </span>
        <span class="explore-muted">Click: go in · Esc or right click: out · scroll: zoom · drag: move</span>
      </p>
      <p class="code-map-spoken" aria-live="polite">
        {spoken()}
      </p>
    </div>
  );
}

const sameSize = (a: Size, b: Size) => a.width === b.width && a.height === b.height;
