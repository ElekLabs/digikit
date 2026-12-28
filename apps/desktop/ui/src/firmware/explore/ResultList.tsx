// The grouped results, as one list for the keyboard: arrows, Home and End move, Enter opens, Escape or Up from
// the first returns to the search field.
import { For, Show, createMemo, createSignal, type JSX } from 'solid-js';
import type {
  FirmwareCpu,
  FirmwareHit,
  FirmwareHits,
  FirmwareParameterRef,
  FirmwareResults,
} from '@digi/workbench-core/host/firmware-index.ts';
import type { ExploreItem } from './exploration';
import { SourceBadge, functionTitle } from './function-name';

const keyOf = (item: ExploreItem) =>
  item.kind === 'parameter' ? `p:${item.id}` : `f:${item.cpu}:${item.entry.toString(16)}`;

/** The results in the order the list shows them. */
export function resultItems(results: FirmwareResults): ExploreItem[] {
  return [
    ...results.parameters.map((found): ExploreItem => ({ kind: 'parameter', id: found.id })),
    ...[...results.dsp.hits, ...results.main.hits].map((hit): ExploreItem => ({
      kind: 'function',
      cpu: hit.cpu,
      entry: hit.entry,
    })),
  ];
}

function Option(props: {
  selected: boolean;
  tabbable: boolean;
  disabled: boolean;
  onFocus(): void;
  onClick(): void;
  aside: string;
  children: JSX.Element;
}): JSX.Element {
  return (
    <button
      type="button"
      role="option"
      class="explore-option"
      aria-selected={props.selected}
      aria-disabled={props.disabled}
      tabindex={props.tabbable ? 0 : -1}
      onFocus={() => props.onFocus()}
      onClick={() => props.onClick()}
    >
      <span class="explore-option-name">{props.children}</span>
      <span class="explore-option-aside">{props.aside}</span>
    </button>
  );
}

export default function ResultList(props: {
  results: FirmwareResults;
  /** The results answer an earlier question: shown dimmed, and they open nothing. */
  stale: boolean;
  /** The processor asked for, if only one. */
  cpu?: FirmwareCpu;
  open?: ExploreItem;
  choose(item: ExploreItem): void;
  leave(): void;
  ref(element: HTMLElement): void;
}): JSX.Element {
  let list!: HTMLDivElement;
  const [focused, setFocused] = createSignal('');
  const keys = createMemo(() => resultItems(props.results).map(keyOf));
  const openKey = () => (props.open ? keyOf(props.open) : '');
  /** The one option in the tab order. */
  const tabKey = () => [focused(), openKey(), keys()[0]].find((key) => key && keys().includes(key));
  const option = (item: ExploreItem) => ({
    get selected() {
      return keyOf(item) === openKey();
    },
    get tabbable() {
      return keyOf(item) === tabKey();
    },
    onFocus: () => setFocused(keyOf(item)),
    get disabled() {
      return props.stale;
    },
    onClick: () => {
      if (!props.stale) props.choose(item);
    },
  });
  /** Nothing is only found where a database could be asked. */
  const nothing = () => {
    const asked = props.results.databases.filter((database) => !props.cpu || database.cpu === props.cpu);
    const ready = asked.filter((database) => database.state === 'ready').length;
    if (!ready) return '';
    return ready === asked.length ? 'Nothing found.' : 'Nothing found in the databases that are ready.';
  };

  function onKeyDown(event: KeyboardEvent) {
    const options = Array.from(list.querySelectorAll<HTMLElement>('[role="option"]'));
    const at = options.indexOf(event.target as HTMLElement);
    if (at < 0) return;
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: options.length - 1 }[event.key];
    if (event.key === 'Escape' || (event.key === 'ArrowUp' && at === 0)) props.leave();
    else if (event.key === 'Enter') options[at]!.click();
    else if (to !== undefined) options[Math.min(to, options.length - 1)]!.focus();
    else return;
    event.preventDefault();
  }

  function Functions(group: { label: string; hits: FirmwareHits }) {
    return (
      <Show when={group.hits.hits.length}>
        <div role="group" aria-label={group.label}>
          <div class="explore-group" aria-hidden="true">
            {group.label}
          </div>
          <For each={group.hits.hits}>
            {(hit: FirmwareHit) => (
              <Option {...option({ kind: 'function', cpu: hit.cpu, entry: hit.entry })} aside={hit.entry.toString(16)}>
                <span>{functionTitle(hit)}</span>
                <SourceBadge of={hit} />
                <Show when={hit.string}>
                  <span class="explore-string">{hit.string}</span>
                </Show>
              </Option>
            )}
          </For>
          <Show when={group.hits.more}>
            <p class="explore-note">More results: type more to narrow them.</p>
          </Show>
        </div>
      </Show>
    );
  }

  return (
    <div
      ref={(element) => {
        list = element;
        props.ref(element);
      }}
      class="explore-list"
      classList={{ stale: props.stale }}
      role="listbox"
      tabindex={-1}
      aria-label="Results"
      onKeyDown={onKeyDown}
    >
      <Show when={props.results.parameters.length}>
        <div role="group" aria-label="Parameters">
          <div class="explore-group" aria-hidden="true">
            Parameters
          </div>
          <For each={props.results.parameters}>
            {(found: FirmwareParameterRef) => (
              <Option {...option({ kind: 'parameter', id: found.id })} aside={`per ${found.scope}`}>
                {found.page} · {found.name}
              </Option>
            )}
          </For>
        </div>
      </Show>
      <Functions label="DSP" hits={props.results.dsp} />
      <Functions label="Main processor" hits={props.results.main} />
      <Show when={!keys().length && nothing()}>
        <p class="explore-note">{nothing()}</p>
      </Show>
    </div>
  );
}
