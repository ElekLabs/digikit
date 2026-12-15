import { decode, drawBits } from '../../dkglyph/preview/bitmap.ts';
import type { GlyphJson } from '../../dkglyph/src/json.ts';
import { playback, restFrame } from './glyph-play.ts';

/**
 * One glyph as a tile: its canvas drawn crisp at `scale`, showing the rest frame; hover or keyboard focus plays it (by kind, see `playback`), leaving resets it.
 * The id and frame count are the tile's title and caption.
 */
export function glyphTile(doc: Document, g: GlyphJson, scale: number): HTMLElement {
  const canvas = doc.createElement('canvas');
  canvas.width = g.w;
  canvas.height = g.h;
  canvas.style.width = `${g.w * scale}px`;
  canvas.style.height = `${g.h * scale}px`;
  canvas.style.imageRendering = 'pixelated';
  const ctx = canvas.getContext('2d')!;
  const show = (frame: number) =>
    drawBits(ctx, decode(g.frames[frame]!, g.w, g.h), g.w, g.h, 0, 0, { scale: 1, grid: false, inverted: false });
  show(restFrame(g));

  const tile = doc.createElement('figure');
  tile.className = 'glyph';
  tile.tabIndex = 0;
  tile.title = `${g.id}: ${g.kind}, ${g.frames.length} frame${g.frames.length === 1 ? '' : 's'}`;
  const caption = doc.createElement('figcaption');
  caption.textContent = `${g.id.split('/').slice(1).join('/')} (${g.frames.length})`;
  tile.append(canvas, caption);

  const { frames, ms } = playback(g);
  let timer: ReturnType<typeof setInterval> | undefined;
  const stop = () => {
    clearInterval(timer);
    timer = undefined;
    show(restFrame(g));
  };
  const play = () => {
    if (timer !== undefined || frames.length < 2) return;
    let i = 0;
    show(frames[0]!);
    timer = setInterval(() => show(frames[++i % frames.length]!), ms);
  };
  for (const [on, off] of [
    ['mouseenter', 'mouseleave'],
    ['focus', 'blur'],
  ] as const) {
    tile.addEventListener(on, play);
    tile.addEventListener(off, stop);
  }
  return tile;
}
