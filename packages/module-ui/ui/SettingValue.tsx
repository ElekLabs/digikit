// The read-only value of a SettingRow, on the right: a muted "not set" when the value is absent.
import type { JSX } from 'solid-js';
import './tokens.css';
import './SettingRow.css';

export default function SettingValue(props: { value: JSX.Element | undefined; empty?: string }) {
  return (
    <span class="dku-value" classList={{ empty: props.value === undefined }}>
      {props.value === undefined ? (props.empty ?? 'not set') : props.value}
    </span>
  );
}
