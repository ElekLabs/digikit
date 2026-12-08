// One row of a SettingsGroup: the label, an optional muted description under it, and the control on the right, centred vertically.
import type { JSX } from 'solid-js';
import { Show } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import './tokens.css';
import './SettingRow.css';

export interface SettingRowProps {
  label: JSX.Element;
  description?: JSX.Element;
  /** A row of one control is a `label`, so a click on the text reaches it; a row of buttons is a `div`. */
  as?: 'label' | 'div';
  children?: JSX.Element;
}

export default function SettingRow(props: SettingRowProps) {
  return (
    <Dynamic component={props.as === 'div' ? 'div' : 'label'} class="dku-row">
      <div class="dku-text">
        <span class="dku-label">{props.label}</span>
        <Show when={props.description}>
          <div class="dku-desc">{props.description}</div>
        </Show>
      </div>
      <Show when={props.children}>
        <div class="dku-control">{props.children}</div>
      </Show>
    </Dynamic>
  );
}
