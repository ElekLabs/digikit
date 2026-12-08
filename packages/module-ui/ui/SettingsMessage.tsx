// A full-width row of a SettingsGroup for a muted note or an ErrorLine: "Reading sources…", "No symbol sources added.".
import type { JSX } from 'solid-js';
import './tokens.css';
import './SettingRow.css';

export default function SettingsMessage(props: { role?: 'status'; children: JSX.Element }) {
  return (
    <div class="dku-row">
      <div class="dku-desc" role={props.role}>
        {props.children}
      </div>
    </div>
  );
}
