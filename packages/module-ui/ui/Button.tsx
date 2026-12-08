// An action button: `primary` for the one action a section leads with, `danger` for a destructive one, `default` for the rest.
import { splitProps, type JSX } from 'solid-js';
import './tokens.css';
import './Button.css';

export interface ButtonProps extends JSX.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'default' | 'primary' | 'danger';
}

export default function Button(props: ButtonProps) {
  const [own, rest] = splitProps(props, ['variant', 'class', 'classList']);
  return (
    <button
      type="button"
      {...rest}
      class={own.class ? `dku-button ${own.class}` : 'dku-button'}
      classList={{
        ...own.classList,
        'dku-primary': own.variant === 'primary',
        'dku-danger': own.variant === 'danger',
      }}
    />
  );
}
