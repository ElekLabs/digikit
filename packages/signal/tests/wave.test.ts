import { expect, test } from 'vitest';
import { floatWavSamples, parseWave, wavBytes } from '../src/index.ts';

test('decodes a standard integer PCM WAV to signed full-scale values', () => {
  // PCM stereo, two frames with 16-bit samples, including one negative full-scale value.
  const wav = Buffer.from(
    '524946462c00000057415645666d7420100000000100020044ac000010b102000400100064617461080000000080004000c00000',
    'hex',
  );
  expect(parseWave(wav)).toEqual({ format: 'pcm', rate: 44100, channels: 2, samples: [-1, 0.5, -0.5, 0] });
});

test('rejects non-finite and truncated rendered WAVs', () => {
  expect(() => parseWave(wavBytes([0, Infinity]))).toThrow('non-finite');
  expect(() => parseWave(wavBytes([0, 1]).subarray(0, -1))).toThrow('Truncated WAV');
});

test('writes the exact bytes of a mono float32 WAV and reads them back', () => {
  const bytes = wavBytes([0, 0.5, -1], 48000);
  expect(Buffer.from(bytes).toString('hex')).toBe(
    '52494646' +
      '30000000' +
      '57415645' +
      '666d7420' +
      '10000000' +
      '0300' +
      '0100' +
      '80bb0000' +
      '00ee0200' +
      '0400' +
      '2000' +
      '64617461' +
      '0c000000' +
      '00000000' +
      '0000003f' +
      '000080bf',
  );
  expect(parseWave(bytes)).toEqual({ format: 'float32', rate: 48000, channels: 1, samples: [0, 0.5, -1] });
  expect([...floatWavSamples(bytes, 'x')]).toEqual([0, 0.5, -1]);
});

test('decodes 8 and 24-bit PCM and reads from a subarray of a larger buffer', () => {
  const pcm = (bits: number, data: string) => {
    const size = data.length / 2;
    const le = (n: number, width: number) => {
      const out = Buffer.alloc(width);
      out.writeUIntLE(n, 0, width);
      return out;
    };
    return Buffer.concat([
      Buffer.from('RIFF'),
      le(36 + size, 4),
      Buffer.from('WAVEfmt '),
      le(16, 4),
      le(1, 2),
      le(1, 2),
      le(8000, 4),
      le(8000 * (bits / 8), 4),
      le(bits / 8, 2),
      le(bits, 2),
      Buffer.from('data'),
      le(size, 4),
      Buffer.from(data, 'hex'),
    ]);
  };
  expect(parseWave(pcm(8, '008080ff')).samples).toEqual([-1, 0, 0, 127 / 128]);
  expect(parseWave(pcm(24, '000080' + '000040' + 'ffff7f')).samples).toEqual([-1, 0.5, 8388607 / 8388608]);
  const padded = Buffer.concat([Buffer.from([1, 2, 3]), pcm(24, '000080')]);
  expect(parseWave(padded.subarray(3)).samples).toEqual([-1]);
});
