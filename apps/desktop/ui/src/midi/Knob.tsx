// One knob of the MIDI Controller: a dial (drag up and down, wheel, arrow keys), a field for a typed value and the button that says what it
// sends. Shift makes a drag fine.
import { createSignal } from 'solid-js';

const PX_PER_STEP = 1.5;
const FINE_PX_PER_STEP = 8;
/** Wheel distance of one step: a trackpad sends many small deltas, a wheel notch about 100. */
const WHEEL_PX = 24;
const RADIUS = 19;
const ARC = 2 * Math.PI * RADIUS * 0.75;

const KEYS: Record<string, (value: number) => number> = {
  ArrowUp: (v) => v + 1,
  ArrowRight: (v) => v + 1,
  ArrowDown: (v) => v - 1,
  ArrowLeft: (v) => v - 1,
  PageUp: (v) => v + 10,
  PageDown: (v) => v - 10,
  Home: () => 0,
  End: () => 127,
};

export default function Knob(props: {
  label: string;
  /** What the knob sends, as text (`CC 74`). */
  address: string;
  value: number;
  disabled: boolean;
  onTurn(value: number): void;
  /** The address button was clicked; `anchor` is the button. */
  onEdit(anchor: HTMLButtonElement): void;
}) {
  const [drag, setDrag] = createSignal<{ y: number; value: number; fine: boolean }>();
  let wheel = 0;
  const name = () => `${props.label}, ${props.address}`;
  const turn = (value: number) => {
    if (!props.disabled) props.onTurn(value);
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
        aria-disabled={props.disabled}
        onPointerDown={(e) => {
          if (e.button !== 0 || props.disabled) return;
          e.preventDefault();
          e.currentTarget.focus();
          e.currentTarget.setPointerCapture(e.pointerId);
          setDrag({ y: e.clientY, value: props.value, fine: e.shiftKey });
        }}
        onPointerMove={(e) => {
          let from = drag();
          if (!from) return;
          // Shift pressed or let go: the drag goes on from where the knob is
          if (e.shiftKey !== from.fine) setDrag((from = { y: e.clientY, value: props.value, fine: e.shiftKey }));
          turn(from.value + (from.y - e.clientY) / (from.fine ? FINE_PX_PER_STEP : PX_PER_STEP));
        }}
        onLostPointerCapture={() => setDrag(undefined)}
        onWheel={(e) => {
          if (props.disabled) return;
          e.preventDefault();
          wheel -= e.deltaMode === 0 ? e.deltaY : e.deltaY * WHEEL_PX;
          const steps = Math.trunc(wheel / WHEEL_PX);
          if (!steps) return;
          wheel -= steps * WHEEL_PX;
          turn(props.value + steps);
        }}
        onKeyDown={(e) => {
          const step = KEYS[e.key];
          if (!step || e.metaKey || e.ctrlKey || e.altKey) return;
          e.preventDefault();
          e.stopPropagation();
          turn(step(props.value));
        }}
      >
        <svg viewBox="0 0 48 48" aria-hidden="true">
          <circle class="track" cx="24" cy="24" r={RADIUS} stroke-dasharray={`${ARC} 999`} />
          <circle
            class="level"
            cx="24"
            cy="24"
            r={RADIUS}
            stroke-dasharray={`${(ARC * props.value) / 127} 999`}
            opacity={props.value ? 1 : 0}
          />
          <circle class="cap" cx="24" cy="24" r="13" />
          <line
            class="pointer"
            x1="24"
            y1="15"
            x2="24"
            y2="21"
            transform={`rotate(${-135 + (270 * props.value) / 127} 24 24)`}
          />
        </svg>
      </div>
      <input
        class="midi-value"
        type="number"
        min="0"
        max="127"
        aria-label={`${props.label} value`}
        disabled={props.disabled}
        value={props.value}
        onChange={(e) => {
          if (e.currentTarget.value !== '') turn(Number(e.currentTarget.value));
          e.currentTarget.value = String(props.value);
        }}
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
