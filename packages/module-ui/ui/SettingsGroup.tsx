// A titled settings section: one rounded card, hairline dividers between its rows, and an optional footer row for the actions of the section.
import type { JSX } from 'solid-js';
import { Show } from 'solid-js';
import './settings.css';
import './SettingsGroup.css';

export interface SettingsGroupProps {
  /** The element id, the target of the section index. */
  id?: string;
  title: string;
  /** One muted sentence under the heading. */
  note?: JSX.Element;
  /** Next to the heading, such as a StatusChip. */
  badge?: JSX.Element;
  /** The action buttons in the last row of the card. */
  footer?: JSX.Element;
  children: JSX.Element;
}

export default function SettingsGroup(props: SettingsGroupProps) {
  const heading = () => (props.id ? `${props.id}-title` : undefined);
  return (
    <section class="set-group" id={props.id} aria-labelledby={heading()}>
      <div class="set-group-head">
        <h2 class="set-heading" id={heading()}>
          {props.title}
        </h2>
        {props.badge}
      </div>
      <Show when={props.note}>
        <p class="set-group-note">{props.note}</p>
      </Show>
      <div class="set-card">
        {props.children}
        <Show when={props.footer}>
          <div class="set-footer">{props.footer}</div>
        </Show>
      </div>
    </section>
  );
}
