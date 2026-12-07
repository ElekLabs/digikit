/** The byte form of a rendered signal for the pins (tests/rig/*.toml): the SHA-256 of its float32 words and the reading of a float32 file. */
import { createHash } from 'node:crypto';

/** The SHA-256 of the samples as little-endian float32 words (the pin of a reference signal). */
export function wordsHash(x: readonly number[]): string {
  return createHash('sha256')
    .update(Buffer.from(Float32Array.from(x).buffer))
    .digest('hex');
}

/** Little-endian float32 file contents to numbers. */
export function readF32(bytes: Uint8Array): number[] {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  return Array.from({ length: Math.floor(bytes.byteLength / 4) }, (_, i) => view.getFloat32(4 * i, true));
}
