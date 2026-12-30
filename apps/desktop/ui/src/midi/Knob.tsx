// One knob of the MIDI Controller: a dial (drag up and down, wheel, arrow keys), a field for a typed value and the button that says what it
// sends. Shift makes a drag fine. A knob without a value (nothing sent yet) shows a dash and an empty arc; the first step or drag starts in
// the middle, Home and End at the ends.
import { Show, createSignal } from 'solid-js';
import { MIDDLE } from './midi-controller';

const PX_PER_STEP = 1.5;
const FINE_PX_PER_STEP = 8;
/** Wheel distance of one step: a trackpad sends many small deltas, a wheel notch about 100. */
const WHEEL_PX = 24;
const RADIUS = 19;
const ARC = 2 * Math.PI * RADIUS * 0.75;

/** The value a key turns to, from a knob's value or none. */
const KEYS: Record<string, (value: number | undefined) => number> = {
  ArrowUp: (v) => step(v, 1),
  ArrowRight: (v) => step(v, 1),
  ArrowDown: (v) => step(v, -1),
  ArrowLeft: (v) => step(v, -1),
  PageUp: (v) => step(v, 10),
  PageDown: (v) => step(v, -10),
  Home: () => 0,
  End: () => 127,
};
const step = (value: number | undefined, by: number) => (value === undefined ? MIDDLE : value + by);

export default function Knob(props: {
  label: string;
  /** What the knob sends, as text (`CC 74`). */
  address: string;
  value: number | undefined;
  disabled: boolean;
  onTurn(value: number): void;
  /** A value was typed. */
  onEnter(value: number): void;
  /** The address button was clicked; `anchor` is the button. */
  onEdit(anchor: HTMLButtonElement): void;
}) {
  const [drag, setDrag] = createSignal<{ y: number; value: number; fine: boolean }>();
  let wheel = 0;
  const name = () => `${props.label}, ${props.address}`;
  const turn = (value: number) => {
    if (!props.disabled) props.onTurn(value);
  };
  let typed = false;
  /** Send what was typed (once), and show what the knob holds. */
  const commit = (field: HTMLInputElement) => {
    if (typed && !props.disabled && field.value !== '') props.onEnter(Number(field.value));
    typed = false;
    field.value = String(props.value ?? '');
  };

  return (
    <div class="midi-knob" role="group" aria-label={name()}>
      <div
        class="midi-dial"
        classList={{ dragging: !!drag() }}
        role="slider"
        tabIndex={props.disabled ? -1 : 0}
        aria-label={name()}
        aria-valuemin={0}
        aria-valuemax={127}
        aria-valuenow={props.value}
        aria-valuetext={props.value === undefined ? 'no value sent' : undefined}
        aria-disabled={props.disabled}
        onPointerDown={(e) => {
          if (e.button !== 0 || props.disabled) return;
          e.preventDefault();
          e.currentTarget.focus();
          e.currentTarget.setPointerCapture(e.pointerId);
          setDrag({ y: e.clientY, value: props.value ?? MIDDLE, fine: e.shiftKey });
        }}
        onPointerMove={(e) => {
          let from = drag();
          if (!from) return;
          // Shift pressed or let go: the drag goes on from where the knob is
          if (e.shiftKey !== from.fine)
            setDrag((from = { y: e.clientY, value: props.value ?? MIDDLE, fine: e.shiftKey }));
          const steps = Math.round((from.y - e.clientY) / (from.fine ? FINE_PX_PER_STEP : PX_PER_STEP));
          // a press that has not moved gives a knob without a value none
          if (steps || props.value !== undefined) turn(from.value + steps);
        }}
        onLostPointerCapture={() => setDrag(undefined)}
        onWheel={(e) => {
          if (props.disabled) return;
          e.preventDefault();
          wheel -= e.deltaMode === 0 ? e.deltaY : e.deltaY * WHEEL_PX;
          const steps = Math.trunc(wheel / WHEEL_PX);
          if (!steps) return;
          wheel -= steps * WHEEL_PX;
          turn(step(props.value, steps));
        }}
        onKeyDown={(e) => {
          const key = KEYS[e.key];
          if (!key || e.metaKey || e.ctrlKey || e.altKey) return;
          e.preventDefault();
          e.stopPropagation();
          turn(key(props.value));
        }}
      >
        <svg viewBox="0 0 48 48" aria-hidden="true">
          <circle class="track" cx="24" cy="24" r={RADIUS} stroke-dasharray={`${ARC} 999`} />
          <Show when={props.value !== undefined}>
            <circle
              class="level"
              cx="24"
              cy="24"
              r={RADIUS}
              stroke-dasharray={`${(ARC * props.value!) / 127} 999`}
              opacity={props.value ? 1 : 0}
            />
          </Show>
          <circle class="cap" cx="24" cy="24" r="13" />
          <Show when={props.value !== undefined}>
            <line
              class="pointer"
              x1="24"
              y1="15"
              x2="24"
              y2="21"
              transform={`rotate(${-135 + (270 * props.value!) / 127} 24 24)`}
            />
          </Show>
        </svg>
      </div>
      <input
        class="midi-value"
        type="number"
        min="0"
        max="127"
        aria-label={`${props.label} value`}
        disabled={props.disabled}
        placeholder="–"
        value={props.value ?? ''}
        onInput={() => (typed = true)}
        onChange={(e) => commit(e.currentTarget)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') commit(e.currentTarget);
        }}
        onBlur={(e) => commit(e.currentTarget)}
      />
      <button
        type="button"
        class="midi-address"
        title="Change what this knob sends"
        aria-label={`${props.label} sends ${props.address}. Change`}
        onClick={(e) => props.onEdit(e.currentTarget)}
      >
        {props.address}
      </button>
    </div>
  );
}
