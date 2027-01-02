// The drawing of each kind of step in the signal path, and of its two frames. 16x16, at the navigation stroke.
import type { NodeKind } from '@digi/devices/topology';
import type { Group } from '@digi/workbench-core/path/frames.ts';
import type { Drawing } from './icons';

/** A filled circle around x, y. */
const dot = (x: number, y: number, r: number) =>
  ['dot', `M${x - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0Z`] as const;

export const PATH_ICONS: Record<NodeKind | Group, string | Drawing> = {
  machine: 'M1.8 3H14.2V13H1.8ZM6 8.5V13M10 8.5V13M5.2 3V8.5H6.8V3M9.2 3V8.5H10.8V3',
  bit_reduction: 'M1.2 8C2.6 1.6 5 1.6 6.8 6.2L7.5 8V10.6H9.4V13.2H12.2V10.6H14V8H14.8',
  // the round wave and the flat one that is made of it
  overdrive: [
    ['faint', 'M3 4.8C3.7 .9 6.1 .9 6.9 4.8M9.1 11.2C9.9 15.1 12.3 15.1 13 11.2'],
    ['line', 'M1.5 8L2.8 4.8H7L9 11.2H13.2L14.5 8'],
  ],
  // the wave and the points that are kept of it
  sample_rate_reduction: [
    ['faint', 'M1.5 8C3 1.5 5.5 1.5 8 8S13 14.5 14.5 8'],
    dot(1.9, 8, 1.35),
    dot(4.9, 3.2, 1.35),
    dot(8, 8, 1.35),
    dot(11.1, 12.8, 1.35),
    dot(14.1, 8, 1.35),
  ],
  dc_filter: 'M1.5 13H3C4.3 13 4 5 6 5H14.5M4 2.5V2.6',
  base_width: 'M1.5 13L4.5 4H11.5L14.5 13',
  filter: 'M1.5 7H6.5C8.5 7 8.3 3 9.7 3C11.3 3 11.3 8.5 14.5 13',
  amp: 'M1.5 13L4.5 3.5L7.5 7.5H11L14.5 13',
  pan: 'M2 5V11M14 5V11M2 8H6M10 8H14M6 5H10V11H6Z',
  level: 'M8 2V6M8 10V14M4.5 6H11.5V10H4.5ZM2 3H3M2 13H3M13 3H14M13 13H14',
  chorus: 'M1.5 6.5C3.3 2.5 5.7 2.5 8 6.5S12.7 10.5 14.5 6.5M1.5 9.5C3.3 5.5 5.7 5.5 8 9.5S12.7 13.5 14.5 9.5',
  // echoes that grow smaller
  delay: [dot(3.9, 8, 2.9), dot(9.6, 8, 1.9), dot(13.7, 8, 1)],
  // a sound and the rings that it leaves
  reverb: [
    dot(2.9, 8, 1.5),
    ['line', 'M5.9 5A4.6 4.6 0 0 1 5.9 11'],
    ['line', 'M8.8 3A8 8 0 0 1 8.8 13'],
    ['dashed', 'M11.7 1.6A11 11 0 0 1 11.7 14.4'],
  ],
  effect: 'M4 2H12V14H4ZM8 9A2.2 2.2 0 1 0 8 4.6A2.2 2.2 0 0 0 8 9ZM6.5 11.7H9.5',
  mixer: 'M3.5 2.5V13.5M8 2.5V13.5M12.5 2.5V13.5M2 10H5M6.5 5H9.5M11 8H14',
  compressor: 'M2 2.5V13.5H14M2.5 13L8 7L13.5 4.8',
  generator: 'M8 14.5A6.5 6.5 0 1 0 8 1.5A6.5 6.5 0 0 0 8 14.5ZM4 8C5 5 6.8 5 8 8S11 11 12 8',
  noise: 'M1.5 8L3 5L4.5 11L6 3L7.5 12.5L9 6L10.5 10.5L12 4L13.3 9.5L14.5 8',
  input: 'M9.5 3H14V13H9.5M2 8H10M7 5L10 8L7 11',
  output: 'M6.5 3H2V13H6.5M6 8H14M11 5L14 8L11 11',
  usb: 'M8 14V2.5M6 4.5L8 2.5L10 4.5M8 11.5L4.5 9.5V7.5M8 9.5L11.5 7.5V5.5',
  sends: 'M2 4H14M11.5 1.5L14 4L11.5 6.5M5 4V12H14M11.5 9.5L14 12L11.5 14.5',
  analogFx: 'M8 13.5A5.5 5.5 0 1 0 8 2.5A5.5 5.5 0 0 0 8 13.5ZM8 8L4.8 4.8',
};
