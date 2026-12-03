// One row of a SettingsGroup: the label, an optional muted description under it, and the control on the right, centred vertically.
import type { JSX } from 'solid-js';
import { Show } from 'solid-js';
import './settings.css';
import './SettingRow.css';

export interface SettingRowProps {
  label: JSX.Element;
  description?: JSX.Element;
  /** A row of one control is a `label`, so a click on the text reaches it; a row of buttons is a `div`. */
  as?: 'label' | 'div';
  children?: JSX.Element;
}

export default function SettingRow(props: SettingRowProps) {
  const body = () => (
    <>
      <div class="set-text">
        <span class="set-label">{props.label}</span>
        <Show when={props.description}>
          <div class="set-desc">{props.description}</div>
        </Show>
      </div>
      <Show when={props.children}>
        <div class="set-control">{props.children}</div>
      </Show>
    </>
  );
  return props.as === 'div' ? <div class="set-row">{body()}</div> : <label class="set-row">{body()}</label>;
}
