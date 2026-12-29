// The Explore tab: one search over both processors, the grouped results and the page of what is open.
import { For, Match, Show, Switch, onMount, type JSX } from 'solid-js';
import type { FirmwareCpu } from '@digi/workbench-core/host/firmware-index.ts';
import { errorText } from '@digi/error-text';
import DatabaseNotices from './DatabaseNotices';
import FunctionPage from './FunctionPage';
import ParameterPage from './ParameterPage';
import ResultList from './ResultList';
import { rowItem } from './row-items';
import type { Exploration } from './exploration';
import './explore.css';

const processors: { cpu?: FirmwareCpu; label: string }[] = [
  { label: 'All' },
  { cpu: 'sharc', label: 'DSP' },
  { cpu: 'coldfire', label: 'Main processor' },
];

export default function ExploreView(props: { exploration: Exploration; back?(): void; backTo?: string }): JSX.Element {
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
  function onKeyDown(event: KeyboardEvent) {
    const results = props.exploration.results();
    if (!results) return;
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
        <label class="explore-field">
          <span aria-hidden="true">⌕</span>
          <input
            ref={field}
            type="search"
            aria-label="Search firmware"
            placeholder="A parameter, a name or an address"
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
        </div>
      </div>
      <Show when={failure()}>
        <p class="explore-error" role="alert">
          {failure()}
          <Show when={rowsFailed()}>
            {(view) => (
              <button type="button" class="explore-chip" onClick={() => view().retry()}>
                Try again
              </button>
            )}
          </Show>
        </p>
      </Show>
      <DatabaseNotices all={props.exploration.databases()} check={props.exploration.check} />
      <div class="explore-split">
        <div class="explore-results">
          <Show when={props.exploration.results()?.found} keyed>
            {(view) => (
              <ResultList
                view={view}
                stale={!!props.exploration.results()?.stale}
                cpu={props.exploration.cpu()}
                open={props.exploration.item()}
                choose={props.exploration.open}
                leave={() => field.focus()}
                ref={(element) => (list = element)}
              />
            )}
          </Show>
        </div>
        <article class="explore-page" aria-label="Details">
          <Switch>
            <Match when={props.exploration.page()?.function}>
              {(found) => (
                <FunctionPage
                  of={found()}
                  open={props.exploration.open}
                  openPair={props.exploration.pairLink(found())}
                />
              )}
            </Match>
            <Match when={props.exploration.page()?.parameter}>
              {(found) => <ParameterPage of={found()} open={props.exploration.open} />}
            </Match>
            <Match when={props.exploration.page()}>
              <p class="explore-note">This database does not have it.</p>
            </Match>
            <Match when={!props.exploration.item()}>
              <p class="explore-note">Select a parameter or a function.</p>
            </Match>
          </Switch>
        </article>
      </div>
    </section>
  );
}
