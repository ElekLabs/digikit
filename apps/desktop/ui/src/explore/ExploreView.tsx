// The Explore page's own view: one search over both processors, the grouped results and the page of what is open.
import { For, Match, Show, Switch, onMount, type JSX } from 'solid-js';
import type { FirmwareCpu } from '@digi/workbench-core/host/firmware-index.ts';
import { errorText } from '@digi/error-text';
import Segmented from '@digi/workbench-core/ui/components/Segmented.tsx';
import DatabaseNotices from './DatabaseNotices';
import DetailPage from './DetailPage';
import RunningSwitches from './live/RunningSwitches';
import { runningStatus } from './live/running-status';
import RunningLine from './live/RunningLine';
import { processorName } from './processor-name';
import MapPanel from './map/MapPanel';
import PathView from './path/PathView';
import type { CreateCodeMapView } from './map/map-view';
import ResultList from './ResultList';
import { rowItem } from './row-items';
import type { Exploration } from './exploration';
import './explore.css';

const modes = [
  { id: 'list', label: 'List' },
  { id: 'map', label: 'Map' },
  { id: 'path', label: 'Path' },
] as const;

const processors: { cpu?: FirmwareCpu; label: string }[] = [
  { label: 'All' },
  { cpu: 'sharc', label: processorName.sharc },
  { cpu: 'coldfire', label: processorName.coldfire },
];

export default function ExploreView(props: {
  exploration: Exploration;
  back?(): void;
  backTo?: string;
  /** What draws the map; a test stands in for it. */
  createMapView?: CreateCodeMapView;
}): JSX.Element {
  let field!: HTMLInputElement;
  let list: HTMLElement | undefined;
  onMount(() => props.exploration.visit());

  const failure = (): string => {
    const error = props.exploration.failure();
    return error ? errorText(error) : '';
  };
  /** The list on screen, when rows of it did not come. */
  const rowsFailed = () => {
    const view = props.exploration.results()?.found;
    return view?.failure() ? view : undefined;
  };
  /** The list on screen: what runs now, while that is asked for. */
  const listed = () =>
    props.exploration.running.shows()
      ? { found: props.exploration.runningList, stale: false }
      : props.exploration.results();
  function onKeyDown(event: KeyboardEvent) {
    const results = listed();
    if (!results || props.exploration.mode() !== 'list') return;
    if (event.key === 'ArrowDown') {
      list?.querySelector<HTMLElement>('[role="option"][tabindex="0"]')?.focus();
    } else if (event.key === 'Enter') {
      const first = results.stale ? undefined : results.found.pages.row(0);
      if (first) props.exploration.open(rowItem(first, results.found.pages.head()!.via));
    } else return;
    event.preventDefault();
  }

  return (
    <section class="explore" aria-label="Explore firmware">
      <div class="explore-search">
        <Show when={props.back}>
          <button type="button" class="explore-chip" onClick={() => props.back?.()}>
            Back to {props.backTo}
          </button>
        </Show>
        <Segmented label="View" options={modes} value={props.exploration.mode()} onChange={props.exploration.setMode} />
        <Show when={props.exploration.mode() !== 'path'}>
          <label class="explore-field">
            <span aria-hidden="true">⌕</span>
            <input
              ref={field}
              type="search"
              aria-label="Search firmware"
              placeholder="Parameter, name or address"
              spellcheck={false}
              autocomplete="off"
              value={props.exploration.text()}
              onInput={(event) => props.exploration.setText(event.currentTarget.value)}
              onKeyDown={onKeyDown}
            />
          </label>
          <div class="explore-chips" role="group" aria-label="Filter">
            <For each={processors}>
              {(processor) => (
                <button
                  type="button"
                  class="explore-chip"
                  aria-pressed={props.exploration.cpu() === processor.cpu}
                  onClick={() => props.exploration.setCpu(processor.cpu)}
                >
                  {processor.label}
                </button>
              )}
            </For>
            <button
              type="button"
              class="explore-chip"
              aria-pressed={props.exploration.namedOnly()}
              onClick={() => props.exploration.setNamedOnly(!props.exploration.namedOnly())}
            >
              Named only
            </button>
            <Show when={props.exploration.mode() === 'list'}>
              <RunningSwitches running={props.exploration.running} />
            </Show>
          </div>
        </Show>
      </div>
      <Show when={failure()}>
        <p class="explore-error" role="alert">
          {failure()}
          <Show when={rowsFailed()}>
            {(view) => (
              <button type="button" class="explore-chip" onClick={() => view().retry()}>
                Retry
              </button>
            )}
          </Show>
        </p>
      </Show>
      <DatabaseNotices all={props.exploration.databases()} check={props.exploration.check} />
      <Show
        when={
          props.exploration.mode() === 'list' &&
          runningStatus(props.exploration.running.state(), props.exploration.release())
        }
      >
        <p class="explore-running">
          <RunningLine exploration={props.exploration} />
        </p>
      </Show>
      <Switch>
        <Match when={props.exploration.mode() === 'map'}>
          <MapPanel exploration={props.exploration} createView={props.createMapView} />
        </Match>
        <Match when={props.exploration.mode() !== 'map'}>
          <div class="explore-split" classList={{ path: props.exploration.mode() === 'path' }}>
            <Show when={props.exploration.mode() === 'list'} fallback={<PathView exploration={props.exploration} />}>
              <div class="explore-results">
                <Show when={listed()?.found} keyed>
                  {(view) => (
                    <ResultList
                      view={view}
                      stale={!!listed()?.stale}
                      cpu={props.exploration.cpu()}
                      open={props.exploration.item()}
                      choose={props.exploration.open}
                      leave={() => field.focus()}
                      ref={(element) => (list = element)}
                    />
                  )}
                </Show>
              </div>
            </Show>
            <article class="explore-page" aria-label="Details">
              <DetailPage exploration={props.exploration} />
            </article>
          </div>
        </Match>
      </Switch>
    </section>
  );
}
