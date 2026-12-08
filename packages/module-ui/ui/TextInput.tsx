// A text or number field of a row. It takes the attributes of an input (`type`, `value`, `onInput`, `disabled`, `aria-label`); `narrow` is for a number.
import { splitProps, type JSX } from 'solid-js';
import './tokens.css';
import './TextInput.css';

export interface TextInputProps extends JSX.InputHTMLAttributes<HTMLInputElement> {
  narrow?: boolean;
}

export default function TextInput(props: TextInputProps) {
  const [own, rest] = splitProps(props, ['narrow', 'class']);
  return (
    <input
      type="text"
      {...rest}
      class={own.class ? `dku-input ${own.class}` : 'dku-input'}
      classList={{ 'dku-narrow': own.narrow }}
    />
  );
}
