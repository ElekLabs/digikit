// A choice from a list: a native select. It takes the attributes of a select (`value`, `onChange`, `disabled`, `aria-label`) and `<option>` children.
import { splitProps, type JSX } from 'solid-js';
import './tokens.css';
import './Select.css';

export type SelectProps = JSX.SelectHTMLAttributes<HTMLSelectElement>;

export default function Select(props: SelectProps) {
  const [own, rest] = splitProps(props, ['class']);
  return <select {...rest} class={own.class ? `dku-select ${own.class}` : 'dku-select'} />;
}
