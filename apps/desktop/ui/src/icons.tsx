// The stroke icons of the workbench buttons (16x16 paths), shared by the Workbench and the UI preview.
import { For } from 'solid-js';

/** A drawing of more than one part: a line, a faint line, a filled dot or a dashed line. */
export type Drawing = readonly (readonly ['line' | 'faint' | 'dot' | 'dashed', string])[];

export function Icon(props: { d: string | Drawing; width?: number }) {
  const parts = (): Drawing => (typeof props.d === 'string' ? [['line', props.d]] : props.d);
  const width = () => props.width ?? 1.6;
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <For each={parts()}>
        {([part, d]) => (
          <path
            d={d}
            fill={part === 'dot' ? 'currentColor' : 'none'}
            stroke={part === 'dot' ? 'none' : 'currentColor'}
            stroke-width={part === 'faint' ? width() - 0.3 : width()}
            stroke-dasharray={part === 'dashed' ? '1 2.4' : undefined}
            opacity={part === 'faint' ? 0.45 : undefined}
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        )}
      </For>
    </svg>
  );
}
export const FOLDER = 'M1.5 4V12.5H14.5V5.5H7.5L6 4Z';
export const RELOAD = 'M13 8A5 5 0 1 1 11.5 4.5M13 2.5V5.5H10';
export const PAUSE = 'M5.5 3V13M10.5 3V13';
export const PLAY = 'M4.5 2.5L12.5 8L4.5 13.5Z';
export const SPEAKER = 'M2.5 6H5L8.5 3V13L5 10H2.5ZM11 5.5a3.5 3.5 0 0 1 0 5';
export const WARNING = 'M8 2.5L14.5 13.5H1.5ZM8 6.5V9.5M8 11.5V11.6';
// a chip with pins: the emulator target
export const CHIP =
  'M4.5 4.5H11.5V11.5H4.5ZM6.5 2.5V4.5M9.5 2.5V4.5M6.5 11.5V13.5M9.5 11.5V13.5M2.5 6.5H4.5M2.5 9.5H4.5M11.5 6.5H13.5M11.5 9.5H13.5';
export const MODULES = 'M2.5 5L8 2.5L13.5 5V11L8 13.5L2.5 11ZM2.5 5L8 7.5L13.5 5M8 7.5V13.5';
export const INFO = 'M8 14.5A6.5 6.5 0 1 0 8 1.5A6.5 6.5 0 0 0 8 14.5ZM8 7.5V11M8 5V5.2';
export const SETTINGS = 'M2 4H6M9 4H14M6 2.5V5.5M2 8H10M13 8H14M10 6.5V9.5M2 12H4M7 12H14M4 10.5V13.5';
// the navigation set, drawn at 1.4 stroke (NAV_STROKE)
export const NAV_STROKE = 1.4;
// a faceplate: a rounded rectangle with a small circle top-left and two lines
export const DEVICE =
  'M2.5 3H13.5Q14 3 14 3.5V12.5Q14 13 13.5 13H2.5Q2 13 2 12.5V3.5Q2 3 2.5 3ZM4.5 5.5V5.6M7 5.5H11.5M4.5 9.5H11.5';
export const WAVEFORM = 'M1.5 8H3L4.5 4L7 12L9 3.5L11 11.5L12.5 8H14.5';
export const TRANSFER = 'M5 13V3M2.5 5.5L5 3L7.5 5.5M11 3V13M8.5 10.5L11 13L13.5 10.5';
// a document with lines
export const FIRMWARE = 'M4 1.5H9.5L12.5 4.5V14.5H4ZM9.5 1.5V4.5H12.5M6 8H10.5M6 10.5H10.5M6 13H8.5';
// the panel toggles: a window with its left strip, its bottom strip, its right strip
export const SIDEBAR = 'M2.5 3H13.5V13H2.5ZM6 3V13';
export const INSTRUMENTS = 'M2.5 3H13.5V13H2.5ZM2.5 9.5H13.5';
export const INSPECTOR = 'M2.5 3H13.5V13H2.5ZM10 3V13';
export const WORKSPACE = 'M2.5 3H13.5V13H2.5ZM2.5 6H13.5';
