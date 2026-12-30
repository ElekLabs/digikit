// A whole number within a range: a native range input (arrow keys step by one, Page Up and Page Down by more, Home and End jump to the ends) with its value written beside it.
// It takes the attributes of an input (`value`, `onInput`, `onChange`, `disabled`, `aria-label`, the pointer and focus events); give it an `aria-label` or put it in a SettingRow.
import { splitProps, type JSX } from 'solid-js';
import './tokens.css';
import './Slider.css';

export interface SliderProps extends Omit<
  JSX.InputHTMLAttributes<HTMLInputElement>,
  'type' | 'role' | 'value' | 'min' | 'max'
> {
  min: number;
  max: number;
  value: number;
}

export default function Slider(props: SliderProps) {
  const [own, rest] = splitProps(props, ['class', 'min', 'max', 'value']);
  return (
    <span class={own.class ? `dku-slider ${own.class}` : 'dku-slider'}>
      <input {...rest} type="range" min={own.min} max={own.max} step={1} value={own.value} />
      {/* the width of the largest value keeps the track from moving as the number changes */}
      <output class="dku-slider-value" style={{ 'min-width': `${String(own.max).length + 1}ch` }}>
        {own.value}
      </output>
    </span>
  );
}
