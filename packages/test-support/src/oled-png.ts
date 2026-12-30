import fs from 'node:fs';
import path from 'node:path';
import { crc32, deflateSync, inflateSync } from 'node:zlib';

import { OLED_FRAME_BYTES, OLED_HEIGHT, OLED_WIDTH, oledPixel } from '@digi/workbench-core/oled-frame.ts';

/** A grayscale PNG of the OLED from its 1024 decoded bytes (layout: workbench-core `oled-frame.ts`), each pixel `scale` times. */
export function oledPng(frame: Uint8Array, scale = 4): Buffer {
  if (frame.length !== OLED_FRAME_BYTES) throw new Error(`OLED frame is ${frame.length} bytes, expected 1024`);
  const w = OLED_WIDTH * scale;
  const h = OLED_HEIGHT * scale;
  const raw = Buffer.alloc((w + 1) * h);
  for (let y = 0; y < h; y++) {
    const sy = Math.floor(y / scale);
    const row = y * (w + 1);
    for (let x = 0; x < w; x++) {
      const sx = Math.floor(x / scale);
      raw[row + 1 + x] = oledPixel(frame, sx, sy) ? 255 : 0;
    }
  }
  const chunk = (type: string, body: Buffer): Buffer => {
    const head = Buffer.alloc(4);
    head.writeUInt32BE(body.length);
    const tail = Buffer.alloc(4);
    tail.writeUInt32BE(crc32(Buffer.concat([Buffer.from(type), body])));
    return Buffer.concat([head, Buffer.from(type), body, tail]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr.set([8, 0, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', deflateSync(raw)),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/** A decoded grayscale PNG: one byte per pixel, top row first; a 1-bit pixel reads as 0 or 255. */
export interface GrayImage {
  width: number;
  height: number;
  pixels: Uint8Array;
}

/**
 * Reads a grayscale PNG of 1 or 8 bits per pixel, not interlaced: the 1-bit goldens of packages/dkstories (sdk/stories/golden) and the 8-bit PNGs of `oledPng`. Any other
 * colour type or bit depth is an error. The filter types of the scanlines are undone, so a PNG another encoder wrote reads too.
 */
export function readGrayPng(png: Uint8Array): GrayImage {
  const buf = Buffer.from(png);
  if (buf.subarray(0, 8).toString('hex') !== '89504e470d0a1a0a') throw new Error('not a PNG');
  let width = 0;
  let height = 0;
  let depth = 0;
  const data: Buffer[] = [];
  for (let at = 8; at < buf.length;) {
    const length = buf.readUInt32BE(at);
    const type = buf.toString('latin1', at + 4, at + 8);
    const body = buf.subarray(at + 8, at + 8 + length);
    if (type === 'IHDR') {
      width = body.readUInt32BE(0);
      height = body.readUInt32BE(4);
      depth = body[8]!;
      if ((depth !== 1 && depth !== 8) || body[9] !== 0 || body[12] !== 0)
        throw new Error('PNG is not 1-bit or 8-bit grayscale without interlacing');
    } else if (type === 'IDAT') data.push(body);
    at += 12 + length;
  }
  const raw = inflateSync(Buffer.concat(data));
  const stride = Math.ceil((width * depth) / 8); // bytes per scanline, and the filter's distance to the left neighbour is one byte
  const bytes = new Uint8Array(stride * height);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)]!;
    for (let x = 0; x < stride; x++) {
      const left = x > 0 ? bytes[y * stride + x - 1]! : 0;
      const up = y > 0 ? bytes[(y - 1) * stride + x]! : 0;
      const upLeft = x > 0 && y > 0 ? bytes[(y - 1) * stride + x - 1]! : 0;
      const p = left + up - upLeft;
      const [pa, pb, pc] = [Math.abs(p - left), Math.abs(p - up), Math.abs(p - upLeft)];
      const paeth = pa <= pb && pa <= pc ? left : pb <= pc ? up : upLeft;
      const predictor = [0, left, up, (left + up) >> 1, paeth][filter];
      if (predictor === undefined) throw new Error(`PNG filter ${filter} is unknown`);
      bytes[y * stride + x] = (raw[y * (stride + 1) + 1 + x]! + predictor) & 255;
    }
  }
  const pixels = new Uint8Array(width * height);
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++)
      pixels[y * width + x] =
        depth === 8 ? bytes[y * stride + x]! : (bytes[y * stride + (x >> 3)]! >> (7 - (x & 7))) & 1 ? 255 : 0;
  return { width, height, pixels };
}

/** What `renderShots` wrote: the PNG files and their count. */
export interface RenderedShots {
  files: string[];
  count: number;
}

/**
 * Render the raw OLED frames (`*.oled`, 1024 bytes each) saved in `directory` as PNG files next to them (3 times the size), in the order of their names. With `copyTo` (the
 * `DIGIKIT_SHOTS` directory of a run) each PNG is copied there too. A frame of another size, or a missing directory, is an error and nothing is written.
 */
export function renderShots(directory: string, copyTo: string | undefined = process.env.DIGIKIT_SHOTS): RenderedShots {
  if (!fs.existsSync(directory) || !fs.statSync(directory).isDirectory())
    throw new Error(`not a shots directory: ${directory}`);
  const frames = fs
    .readdirSync(directory)
    .filter((name) => name.endsWith('.oled'))
    .toSorted()
    .map((name) => ({ name, raw: fs.readFileSync(path.join(directory, name)) }));
  for (const { name, raw } of frames)
    if (raw.length !== OLED_FRAME_BYTES)
      throw new Error(`${path.join(directory, name)}: expected ${OLED_FRAME_BYTES} OLED bytes, got ${raw.length}`);
  if (copyTo) fs.mkdirSync(copyTo, { recursive: true });
  const files = frames.map(({ name, raw }) => {
    const destination = path.join(directory, `${name.slice(0, -'.oled'.length)}.png`);
    fs.writeFileSync(destination, oledPng(raw, 3));
    if (copyTo) {
      const copied = path.join(copyTo, path.basename(destination));
      if (path.resolve(copied) !== path.resolve(destination)) fs.copyFileSync(destination, copied);
    }
    return destination;
  });
  return { files, count: files.length };
}
