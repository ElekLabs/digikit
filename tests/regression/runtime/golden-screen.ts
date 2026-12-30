import { readGrayPng, repoRoot } from '@digi/test-support';
import { oledPixel } from '@digi/workbench-core/oled-frame.ts';
import fs from 'node:fs';
import path from 'node:path';

/**
 * The device's screen against a host golden of `sdk/stories` (docs/design/design-system.md section 8). The device draws the firmware font and the golden ours, so the letters differ in
 * corner pixels: outside the boxes of the texts the pixels are compared one by one, and inside a box only the ink of the two sides is reported, for the caller's rule.
 */
export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** What one side shows in one box. */
export interface Ink {
  /** The lit pixels. */
  count: number;
  /** Dark letters on a lit ground (the cursor's row, a title bar): most of the box is lit. */
  inverted: boolean;
  /** The rows holding a pixel of the letters, ascending. */
  rows: number[];
  /** The first and last column of the letters. */
  first: number;
  last: number;
}

export interface Comparison {
  /** The pixels that differ outside the boxes, and the rectangle they lie in (absent when none differ). */
  different: number;
  within?: { x0: number; y0: number; x1: number; y1: number };
  boxes: { golden: Ink; device: Ink }[];
}

export type Golden = ReturnType<typeof readGrayPng>;

export const goldenDir = (device: string) => path.join(repoRoot(), 'sdk/stories/golden', device);

export const readGolden = (device: string, name: string): Golden =>
  readGrayPng(fs.readFileSync(path.join(goldenDir(device), `${name}.png`)));

/** The text boxes the story runner wrote beside a golden (`DK_STORY_BOXES`). */
export const readBoxes = (device: string, name: string): Rect[] =>
  (JSON.parse(fs.readFileSync(path.join(goldenDir(device), `${name}.boxes.json`), 'utf8')) as number[][]).map(
    ([x, y, w, h]) => ({ x: x!, y: y!, w: w!, h: h! }),
  );

interface Pixel {
  x: number;
  y: number;
  on: boolean;
}

/**
 * The letters of one box. `beside` are the pixels in the columns at its two sides, outside every box: they show the ground the box stands on.
 * Most of a box is lit under dark letters on a lit ground (a highlight), but also under dense lit letters with a line below them, as in a key cap. The second case has a dark top row
 * and a dark ground beside it: its letters are the lit pixels, and a row that is lit from end to end is the line, not a letter.
 */
function inkOf(pixels: readonly Pixel[], beside: readonly Pixel[]): Ink {
  const count = pixels.filter((p) => p.on).length;
  const ys = pixels.map((p) => p.y);
  const edges = [Math.min(...ys), Math.max(...ys)];
  const darkTop = !pixels.some((p) => p.y === edges[0] && p.on);
  const darkBeside = 2 * beside.filter((p) => !p.on).length > beside.length;
  const mostlyLit = 2 * count > pixels.length;
  const underlined = mostlyLit && darkTop && darkBeside;
  const inverted = mostlyLit && !underlined;
  const lines = underlined ? [...new Set(ys)].filter((y) => pixels.every((p) => p.y !== y || p.on)) : [];
  // the highlight can be a row shorter than the box: an edge row with no pixel of the ground is beside it
  const short = inverted ? edges.filter((y) => !pixels.some((p) => p.y === y && p.on)) : [];
  const letters = pixels.filter((p) => p.on !== inverted && !short.includes(p.y) && !lines.includes(p.y));
  const columns = letters.map((p) => p.x);
  return {
    count,
    inverted,
    rows: [...new Set(letters.map((p) => p.y))].toSorted((a, b) => a - b),
    first: Math.min(...columns),
    last: Math.max(...columns),
  };
}

/**
 * Compare `area` of the screen `frame` with the golden. Each box is one or more rectangles, in the coordinates of the area. Positions in the result are the area's too.
 */
export function compareToGolden(
  golden: Golden,
  frame: Uint8Array,
  area: Rect,
  boxes: readonly (readonly Rect[])[],
): Comparison {
  const result: Omit<Comparison, 'boxes'> = { different: 0 };
  const sides = boxes.map(() => ({
    golden: [] as Pixel[],
    device: [] as Pixel[],
    beside: { golden: [] as Pixel[], device: [] as Pixel[] },
  }));
  for (let y = 0; y < area.h; y++)
    for (let x = 0; x < area.w; x++) {
      const g = golden.pixels[(area.y + y) * golden.width + area.x + x]! > 127;
      const d = oledPixel(frame, area.x + x, area.y + y);
      const i = boxes.findIndex((rects) => rects.some((b) => x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h));
      if (i >= 0) {
        sides[i]!.golden.push({ x, y, on: g });
        sides[i]!.device.push({ x, y, on: d });
        continue;
      }
      boxes.forEach((rects, n) => {
        if (rects.some((b) => (x === b.x - 1 || x === b.x + b.w) && y >= b.y && y < b.y + b.h)) {
          sides[n]!.beside.golden.push({ x, y, on: g });
          sides[n]!.beside.device.push({ x, y, on: d });
        }
      });
      if (g !== d) {
        result.different++;
        const at = (result.within ??= { x0: x, y0: y, x1: x, y1: y });
        at.x0 = Math.min(at.x0, x);
        at.y0 = Math.min(at.y0, y);
        at.x1 = Math.max(at.x1, x);
        at.y1 = Math.max(at.y1, y);
      }
    }
  return {
    ...result,
    boxes: sides.map((side) => ({
      golden: inkOf(side.golden, side.beside.golden),
      device: inkOf(side.device, side.beside.device),
    })),
  };
}

/**
 * The rows and columns of the letters of a box as text: equal texts are a text at the same place. The rows of the ground are left out: where a box holds one letter, a corner pixel that
 * only one of the fonts has fills its row.
 */
export const inkShape = (ink: Ink): string =>
  `${ink.inverted ? 'dark' : 'lit'} letters in rows ${ink.rows.join(',')} columns ${ink.first}..${ink.last}`;

/**
 * The strict rule over a comparison: no pixel differs outside the boxes, and each box has its letters in the same rows, on the same ground, with the same first and last column as
 * the golden. A text a row or a column off, or another text of another width, fails; a corner pixel of a letter does not.
 */
export function mismatchesOf({ different, within, boxes }: Comparison): string[] {
  const out = different ? [`${different} pixels differ outside the text boxes, within ${JSON.stringify(within)}`] : [];
  boxes.forEach((box, i) => {
    if (inkShape(box.golden) !== inkShape(box.device))
      out.push(`text box ${i}: golden ${inkShape(box.golden)}, device ${inkShape(box.device)}`);
  });
  return out;
}
