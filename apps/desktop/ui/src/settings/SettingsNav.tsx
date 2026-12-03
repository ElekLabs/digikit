// The section index at the left of the Settings page: a link per section that scrolls to it, and the current section marked.
import { For, Show } from 'solid-js';
import { sectionGroups } from './settings-sections';
import './SettingsNav.css';

export default function SettingsNav(props: { current: string | undefined; go(id: string): void }) {
  const link = (id: string, label: string, sub = false) => (
    <a
      href={`#${id}`}
      classList={{ 'nav-sub': sub }}
      aria-current={props.current === id ? 'true' : undefined}
      onClick={(event) => {
        event.preventDefault();
        props.go(id);
      }}
    >
      {label}
    </a>
  );
  return (
    <nav class="settings-nav" aria-label="Settings sections">
      <For each={sectionGroups}>
        {(group) => (
          <div class="settings-nav-group">
            <Show when={group.id} fallback={<span class="nav-group-label">{group.label}</span>}>
              {(id) => link(id(), group.label)}
            </Show>
            <For each={group.items}>{(item) => link(item.id, item.label, true)}</For>
          </div>
        )}
      </For>
    </nav>
  );
}
