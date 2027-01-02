// The style of an element at its place in the picture.
import type { Rect } from '@digi/workbench-core/path/layout.ts';

export const placed = ([x, y, width, height]: Rect) => ({
  left: `${x}px`,
  top: `${y}px`,
  width: `${width}px`,
  height: `${height}px`,
});
