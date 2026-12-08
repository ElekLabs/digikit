// A sub-heading row inside a SettingsGroup card, for a part of the section such as the new-workspace defaults.
import type { JSX } from 'solid-js';
import './tokens.css';
import './SettingsGroup.css';

export default function SettingsSubhead(props: { children: JSX.Element }) {
  return <h3 class="dku-subhead">{props.children}</h3>;
}
