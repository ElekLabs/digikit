// An on/off setting: a native checkbox drawn as a switch. It takes the attributes of an input (`checked`, `onChange`, `disabled`, `aria-label`).
import { splitProps, type JSX } from 'solid-js';
import './Switch.css';

export type SwitchProps = Omit<JSX.InputHTMLAttributes<HTMLInputElement>, 'type' | 'role'>;

export default function Switch(props: SwitchProps) {
  const [own, rest] = splitProps(props, ['class']);
  return <input {...rest} type="checkbox" role="switch" class={own.class ? `dku-switch ${own.class}` : 'dku-switch'} />;
}
