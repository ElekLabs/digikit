// The section index at the left of the Settings page: a link per section that scrolls to it, and the current section marked.
import { For } from 'solid-js';
import { sections } from './settings-sections';
import './SettingsNav.css';

export default function SettingsNav(props: { current: string | undefined; go(id: string): void }) {
  return (
    <nav class="settings-nav" aria-label="Settings sections">
      <For each={sections}>
        {(section) => (
          <a
            href={`#${section.id}`}
            aria-current={props.current === section.id ? 'true' : undefined}
            onClick={(event) => {
              event.preventDefault();
              props.go(section.id);
            }}
          >
            {section.label}
          </a>
        )}
      </For>
    </nav>
  );
}
