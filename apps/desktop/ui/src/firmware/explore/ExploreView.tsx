// The Explore tab: one search over both processors, the grouped results and the page of what is open.
import { For, Match, Show, Switch, onMount, type JSX } from 'solid-js';
import type { FirmwareCpu } from '@digi/workbench-core/host/firmware-index.ts';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import { errorText } from '@digi/error-text';
import Databases from './Databases';
import FunctionPage from './FunctionPage';
import ParameterPage from './ParameterPage';
import ResultList, { resultItems } from './ResultList';
import type { ExploreModel } from './model';
import './explore.css';

const processors: { cpu?: FirmwareCpu; label: string }[] = [
  { label: 'All' },
  { cpu: 'sharc', label: 'DSP' },
  { cpu: 'coldfire', label: 'Main processor' },
];

export default function ExploreView(props: { model: ExploreModel; back?(): void }): JSX.Element {
  let field!: HTMLInputElement;
  let list: HTMLElement | undefined;
  onMount(() => props.model.visit());

  const results = () =>
    props.model.text().trim() && !props.model.results.error ? settled(props.model.results) : undefined;
  /** The page of what is open now, not of what was open before. */
  const page = () => {
    const found = props.model.page.error ? undefined : settled(props.model.page);
    return found?.open === props.model.item() ? found : undefined;
  };
  const failure = (): string => {
    const model = props.model;
    const error: unknown = model.releases.error ?? model.databases.error ?? model.results.error ?? model.page.error;
    return error ? errorText(error) : '';
  };
  const pairRelease = () => {
    const name = page()?.function?.pair?.release;
    return settled(props.model.releases)?.find((release) => `${release.device}-${release.firmware}` === name);
  };

  function onKeyDown(event: KeyboardEvent) {
    const found = results();
    if (!found) return;
    if (event.key === 'ArrowDown') {
      list?.querySelector<HTMLElement>('[role="option"][tabindex="0"]')?.focus();
    } else if (event.key === 'Enter') {
      const first = resultItems(found)[0];
      if (first) props.model.open(first);
    } else return;
    event.preventDefault();
  }

  return (
    <section class="explore" aria-label="Explore firmware">
      <div class="explore-search">
        <Show when={props.back}>
          <button type="button" class="explore-chip" onClick={() => props.back?.()}>
            Back to Profile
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
            value={props.model.text()}
            onInput={(event) => props.model.setText(event.currentTarget.value)}
            onKeyDown={onKeyDown}
          />
        </label>
        <div class="explore-chips" role="group" aria-label="Filter">
          <For each={processors}>
            {(processor) => (
              <button
                type="button"
                class="explore-chip"
                aria-pressed={props.model.cpu() === processor.cpu}
                onClick={() => props.model.setCpu(processor.cpu)}
              >
                {processor.label}
              </button>
            )}
          </For>
          <button
            type="button"
            class="explore-chip"
            aria-pressed={props.model.namedOnly()}
            onClick={() => props.model.setNamedOnly(!props.model.namedOnly())}
          >
            Named only
          </button>
        </div>
      </div>
      <Show when={failure()}>
        <p class="explore-error" role="alert">
          {failure()}
        </p>
      </Show>
      <Databases all={settled(props.model.databases) ?? []} check={props.model.check} />
      <div class="explore-split">
        <div class="explore-results">
          <Show when={results()}>
            {(found) => (
              <ResultList
                results={found()}
                open={props.model.item()}
                choose={props.model.open}
                leave={() => field.focus()}
                ref={(element) => (list = element)}
              />
            )}
          </Show>
        </div>
        <article class="explore-page" aria-label="Details">
          <Switch>
            <Match when={page()?.function}>
              {(found) => (
                <FunctionPage
                  of={found()}
                  open={props.model.open}
                  openPair={
                    pairRelease()
                      ? () =>
                          props.model.openIn(pairRelease()!.sha256, {
                            kind: 'function',
                            cpu: found().cpu,
                            entry: found().pair!.entry,
                          })
                      : undefined
                  }
                />
              )}
            </Match>
            <Match when={page()?.parameter}>{(found) => <ParameterPage of={found()} open={props.model.open} />}</Match>
            <Match when={page()}>
              <p class="explore-note">This database does not have it.</p>
            </Match>
            <Match when={!props.model.item()}>
              <p class="explore-note">Search for a parameter, a function name or an address.</p>
            </Match>
          </Switch>
        </article>
      </div>
    </section>
  );
}
