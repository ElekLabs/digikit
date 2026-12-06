import { floatWav } from './float-wav.ts';
import { FS } from './rate.ts';

/** The mono/stereo formats a render or an external recording can bring to the comparison. */
export interface Wave {
  rate: number;
  channels: number;
  format: 'float32' | 'pcm';
  samples: number[];
}

const view = (bytes: Uint8Array) => new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);

/** `length` Latin-1 characters at `at`. */
const text = (bytes: Uint8Array, at: number, length: number) =>
  String.fromCharCode(...bytes.subarray(at, at + length));

const hex = (bytes: Uint8Array) => Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');

/** The signed little-endian integer of `size` (1 to 4) bytes at `at`. */
function intLE(v: DataView, at: number, size: number): number {
  if (size === 2) return v.getInt16(at, true);
  if (size === 3) return (v.getUint16(at, true) | (v.getInt8(at + 2) << 16));
  return v.getInt32(at, true);
}

function waveLayout(bytes: Uint8Array) {
  const bv = view(bytes);
  if (text(bytes, 0, 4) !== 'RIFF' || text(bytes, 8, 4) !== 'WAVE')
    throw new Error('Expected a little-endian RIFF/WAVE file.');
  const end = 8 + bv.getUint32(4, true);
  if (end > bytes.length || end < 12) throw new Error('Truncated WAV.');
  let fmt: Uint8Array | undefined;
  let data: Uint8Array | undefined;
  for (let pos = 12; pos + 8 <= end;) {
    const tag = text(bytes, pos, 4);
    const size = bv.getUint32(pos + 4, true);
    const next = pos + 8 + size;
    if (next > end) throw new Error(`Truncated WAV ${tag.trim()} chunk.`);
    if (tag === 'fmt ' && !fmt) fmt = bytes.subarray(pos + 8, next);
    if (tag === 'data' && !data) data = bytes.subarray(pos + 8, next);
    pos = next + (size & 1);
  }
  if (!fmt || fmt.length < 16 || !data) throw new Error('WAV is missing a format or data chunk.');

  const fv = view(fmt);
  let tag = fv.getUint16(0, true);
  const channels = fv.getUint16(2, true);
  const rate = fv.getUint32(4, true);
  const align = fv.getUint16(12, true);
  const bits = fv.getUint16(14, true);
  if (
    tag === 0xfffe &&
    fmt.length >= 40 &&
    fv.getUint16(16, true) >= 22 &&
    hex(fmt.subarray(26, 40)) === '000000001000800000aa00389b71'
  )
    tag = fv.getUint16(24, true);
  if (!((tag === 3 && bits === 32) || (tag === 1 && [8, 16, 24, 32].includes(bits))))
    throw new Error('Supported WAV encodings are float32 and integer PCM (8, 16, 24, 32 bit).');
  if (
    channels < 1 ||
    channels > 2 ||
    rate < 100 ||
    align !== (bits / 8) * channels ||
    data.length === 0 ||
    data.length % align !== 0
  )
    throw new Error('Expected a nonempty mono or stereo WAV with complete frames.');
  return { tag, bits, channels, rate, data };
}

/** Check the format and frame boundaries without decoding samples. */
export function validateWave(bytes: Uint8Array): void {
  waveLayout(bytes);
}

export function parseWave(bytes: Uint8Array): Wave {
  const { tag, bits, channels, rate, data } = waveLayout(bytes);
  const dv = view(data);
  const scale = 2 ** (bits - 1);
  const stride = bits / 8;
  const samples = Array.from({ length: data.length / stride }, (_, i) => {
    const at = i * stride;
    const v = tag === 3 ? dv.getFloat32(at, true) : (bits === 8 ? data[at]! - 128 : intLE(dv, at, stride)) / scale;
    if (!Number.isFinite(v)) throw new Error('WAV contains non-finite samples.');
    return v;
  });
  return { rate, channels, format: tag === 3 ? 'float32' : 'pcm', samples };
}

/** The samples of a float32 WAV (`parseWave`'s decode), with the rate and channel count; any other format is an error. */
export function parseFloatWav(d: Uint8Array): { rate: number; channels: number; samples: number[] } {
  const { format, ...pcm } = parseWave(d);
  if (format !== 'float32') throw new Error('Expected an IEEE float WAV.');
  return pcm;
}

/**
 * The interleaved samples of an IEEE-float WAV (format 3) as float32, walking the chunks leniently: the data chunk is cut to the file when it
 * claims more, and the rate, channel count and frame alignment are not checked. Differs from `parseFloatWav`, which validates the layout and
 * returns numbers. `name` prefixes the errors.
 */
export function floatWavSamples(d: Uint8Array, name: string): Float32Array {
  const dv = view(d);
  if (text(d, 0, 4) !== 'RIFF' || text(d, 8, 4) !== 'WAVE')
    throw new Error(`${name}: not a WAV`);
  let pos = 12;
  let format = 0;
  while (pos + 8 <= d.length) {
    const tag = text(d, pos, 4);
    const size = dv.getUint32(pos + 4, true);
    if (tag === 'fmt ') format = dv.getUint16(pos + 8, true);
    else if (tag === 'data') {
      if (format !== 3) throw new Error(`${name}: expected an IEEE float WAV, format ${format}`);
      const out = new Float32Array(Math.floor(Math.min(size, d.length - pos - 8) / 4));
      for (let i = 0; i < out.length; i++) out[i] = dv.getFloat32(pos + 8 + 4 * i, true);
      return out;
    }
    pos += 8 + size + (size & 1);
  }
  throw new Error(`${name}: no data chunk`);
}

/** Float32 WAV (format 3) bytes; `x` holds the channels interleaved (mono by default). */
export function wavBytes(x: readonly number[], rate = FS, channels = 1): Uint8Array {
  return floatWav(x, rate, channels);
}
