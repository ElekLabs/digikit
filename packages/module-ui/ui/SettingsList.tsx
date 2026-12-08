// The rows of a SettingsGroup as a list, one `<li>` each, hairline dividers between them. It takes the attributes of a `ul` (`aria-label`, `class`).
import { splitProps, type JSX } from 'solid-js';
import './tokens.css';
import './SettingsGroup.css';

export default function SettingsList(props: JSX.HTMLAttributes<HTMLUListElement>) {
  const [own, rest] = splitProps(props, ['class']);
  return <ul {...rest} class={own.class ? `dku-list ${own.class}` : 'dku-list'} />;
}
