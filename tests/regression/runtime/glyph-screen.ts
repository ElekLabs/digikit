import { litPixels, pollUntil, repoRoot } from '@digi/test-support';
import { execFileSync } from 'node:child_process';
import path from 'node:path';

/** The OLED size. */
export const W = 128;
export const H = 64;

/** One glyph of the set: its frames (or states) as pixel grids. */
export interface Glyph {
  id: string;
  w: number;
  h: number;
  frames: boolean[][][];
}

/** The glyphs of the default set, from the glyph tool's own export (`glyphs.mjs json`): one source for the frames the firmware draws. */
export function glyphSet(): Glyph[] {
  const out = execFileSync('node', [path.join(repoRoot(), 'packages/dkglyph/cli/glyphs.mjs'), 'json'], {
    cwd: repoRoot(),
    maxBuffer: 64 * 1024 * 1024,
  });
  const set = JSON.parse(out.toString()) as { glyphs: { id: string; w: number; h: number; frames: string[] }[] };
  return set.glyphs.map((g) => ({
    id: g.id,
    w: g.w,
    h: g.h,
    frames: g.frames.map((hex) => {
      const bytes = Buffer.from(hex, 'hex');
      // one hex string per frame: w*h bits, row-major, MSB first
      return Array.from({ length: g.h }, (_, y) =>
        Array.from({ length: g.w }, (_, x) => ((bytes[(y * g.w + x) >> 3]! >> (7 - ((y * g.w + x) & 7))) & 1) === 1),
      );
    }),
  }));
}

/** The glyph `id` of the set. */
export function glyphById(set: Glyph[], id: string): Glyph {
  const g = set.find((x) => x.id === id);
  if (!g) throw new Error(`no glyph ${id} in the set`);
  return g;
}

/** The OLED as a grid of lit pixels. */
export async function grid(session: { frameBytes(): Promise<Uint8Array> }): Promise<boolean[][]> {
  const frame = await session.frameBytes();
  return Array.from({ length: H }, (_, y) =>
    Array.from({ length: W }, (_, x) => litPixels(frame, x, x + 1, y, y + 1) === 1),
  );
}

/** Where a frame of the glyph is on the screen exactly lit as drawn or all inverted (the selected cell's XOR highlight), as `{ frame, x, y }`. A frame with no lit or all lit pixels is no evidence (it equals any blank or full area) and is skipped. */
export function found(screen: boolean[][], glyph: Glyph): { frame: number; x: number; y: number }[] {
  const hits: { frame: number; x: number; y: number }[] = [];
  glyph.frames.forEach((f, frame) => {
    const lit = f.flat().filter(Boolean).length;
    if (lit === 0 || lit === glyph.w * glyph.h) return;
    for (let y = 0; y + glyph.h <= H; y++) {
      for (let x = 0; x + glyph.w <= W; x++) {
        let same = true;
        let inverted = true;
        for (let r = 0; r < glyph.h && (same || inverted); r++) {
          for (let c = 0; c < glyph.w; c++) {
            if (screen[y + r]![x + c]! === f[r]![c]!) inverted = false;
            else same = false;
          }
        }
        if (same || inverted) hits.push({ frame, x, y });
      }
    }
  });
  return hits;
}

/** The pixels of the `w` x `h` area at (x, y) as a string, equal strings are equal pictures. */
export const area = (screen: boolean[][], x: number, y: number, w: number, h: number) =>
  screen
    .slice(y, y + h)
    .map((row) =>
      row
        .slice(x, x + w)
        .map((on) => (on ? '1' : '0'))
        .join(''),
    )
    .join('/');

/** The screen as text, for a failure message. */
export const picture = (screen: boolean[][]) =>
  screen.map((row) => row.map((on) => (on ? '#' : '.')).join('')).join('\n');

/** The screen once the glyph shows whole again: the value popup of the title bar covers the top rows of the cell while the encoder is active, so the frame is read when the pixels are the glyph's own. */
export async function settledGlyph(
  runtime: { session: { frameBytes(): Promise<Uint8Array> }; clock: Parameters<typeof pollUntil>[0] },
  glyph: Glyph,
  within: string,
) {
  return pollUntil(
    runtime.clock,
    () => grid(runtime.session),
    (screen) => found(screen, glyph).length > 0,
    {
      withinMs: 10_000,
      intervalMs: 250,
      message: () => `the glyph is whole again after ${within}`,
    },
  );
}

/** The one place of the glyph `id` on the screen (its first frame only for the slot icon, any frame for a value glyph such as the tune knob), or undefined when it is not drawn. */
export function placeOf(
  screen: boolean[][],
  id: string,
  firstFrameOnly: boolean,
): { x: number; y: number; w: number; h: number } | undefined {
  const glyph = glyphById(glyphSet(), id);
  const places = new Set(
    found(screen, glyph)
      .filter((h) => !firstFrameOnly || h.frame === 0)
      .map((h) => `${h.x},${h.y}`),
  );
  if (places.size === 0) return undefined;
  if (places.size !== 1) throw new Error(`${places.size} places of ${id} on the page, expected one`);
  const [x, y] = [...places][0]!.split(',').map(Number);
  return { x: x!, y: y!, w: glyph.w, h: glyph.h };
}
