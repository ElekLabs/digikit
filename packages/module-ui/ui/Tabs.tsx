// A row of tabs: one Tab stop, then the arrow keys, Home and End. The caller keeps the selected tab and renders each panel with
// `role="tabpanel"` and the id in `panel`.
import { For, splitProps, type JSX } from 'solid-js';
import './tokens.css';
import './Tabs.css';

export interface Tab<T extends string = string> {
  id: T;
  label: string;
  /** the id of the element this tab shows */
  panel: string;
}

export interface TabsProps<T extends string> extends Omit<JSX.HTMLAttributes<HTMLDivElement>, 'role' | 'onSelect'> {
  tabs: readonly Tab<T>[];
  selected: T;
  onSelect: (id: T) => void;
}

export default function Tabs<T extends string>(props: TabsProps<T>) {
  const [own, rest] = splitProps(props, ['class', 'tabs', 'selected', 'onSelect']);
  const move = (event: KeyboardEvent & { currentTarget: HTMLElement }) => {
    const count = own.tabs.length;
    const at = own.tabs.findIndex((tab) => tab.id === own.selected);
    const to = { ArrowLeft: at + count - 1, ArrowRight: at + 1, Home: 0, End: count - 1 }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    own.onSelect(own.tabs[to % count]!.id);
    event.currentTarget.querySelectorAll<HTMLButtonElement>('[role="tab"]')[to % count]?.focus();
  };
  return (
    <div
      {...rest}
      tabIndex={-1}
      role="tablist"
      class={own.class ? `dku-tabs ${own.class}` : 'dku-tabs'}
      onKeyDown={move}
    >
      <For each={own.tabs}>
        {(tab) => (
          <button
            type="button"
            role="tab"
            class="dku-tab"
            id={`${tab.panel}-tab`}
            aria-controls={tab.panel}
            aria-selected={tab.id === own.selected}
            tabIndex={tab.id === own.selected ? 0 : -1}
            onClick={() => own.onSelect(tab.id)}
          >
            {tab.label}
          </button>
        )}
      </For>
    </div>
  );
}
