import { createCanvas, loadImage } from '@napi-rs/canvas';

/** A PNG scaled up by an integer factor with nearest-neighbour sampling, so the 1-bit pixels stay square and crisp. */
export async function scalePng(png: Uint8Array, factor: number): Promise<Buffer> {
  const image = await loadImage(Buffer.from(png));
  const canvas = createCanvas(image.width * factor, image.height * factor);
  const ctx = canvas.getContext('2d');
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(image, 0, 0, canvas.width, canvas.height);
  return canvas.toBuffer('image/png');
}
