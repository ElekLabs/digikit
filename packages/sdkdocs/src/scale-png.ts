import { createCanvas, loadImage } from '@napi-rs/canvas';

import type { Box } from './story-manifest.ts';

/** The part `box` of a PNG (else all of it) scaled up by an integer factor with nearest-neighbour sampling, so the 1-bit pixels stay square and crisp. */
export async function scalePng(png: Uint8Array, factor: number, box?: Box): Promise<Buffer> {
  const image = await loadImage(Buffer.from(png));
  const from = box ?? { x: 0, y: 0, width: image.width, height: image.height };
  const canvas = createCanvas(from.width * factor, from.height * factor);
  const ctx = canvas.getContext('2d');
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(image, from.x, from.y, from.width, from.height, 0, 0, canvas.width, canvas.height);
  return canvas.toBuffer('image/png');
}
