import { expect, test } from 'vitest';
import { samplerClient, samplerProfileRows } from '../src/sampler.ts';

/** A page as the debug module writes it (modules/tool/digikit/debug, "Sampler"). */
function page(window: number, total: number, first: number, rows: [number, number][]) {
  const out = new Uint8Array(32 + rows.length * 8);
  const view = new DataView(out.buffer);
  out.set([1, 1]);
  view.setUint16(2, 1000);
  view.setUint32(4, window);
  [500, 100, 20, 3, 2].forEach((word, i) => view.setUint32(8 + i * 4, word));
  view.setUint16(28, total);
  view.setUint16(30, first);
  rows.forEach(([addr, count], i) => {
    view.setUint32(32 + i * 8, addr);
    view.setUint32(36 + i * 8, count);
  });
  return out;
}

test('a window is all its pages, asked with the window the reader has, and becomes dk.profile rows', async () => {
  const asked: [string, number[]][] = [];
  const pages = [page(8, 2, 0, [[0x40000100, 7]]), page(8, 2, 1, [[0x40000200, 1]])];
  const client = samplerClient({
    sampler: async (command, body) => {
      asked.push([command, [...body]]);
      return pages.shift()!;
    },
  });
  const window = await client.read(7);
  expect(asked).toEqual([
    ['read', [0, 0, 0, 7, 0, 0]],
    ['read', [0, 0, 0, 7, 0, 1]],
  ]);
  expect(window).toMatchObject({ window: 8, taken: 500, idle: 100, handler: 20, outside: 3, dropped: 2 });
  expect(samplerProfileRows(window)).toEqual([
    { cpu: 'cf', addr: 0x40000100, count: 7, series: 'pc' },
    { cpu: 'cf', addr: 0x40000200, count: 1, series: 'pc' },
  ]);
});

test('pages of two windows are never joined', async () => {
  const pages = [page(8, 2, 0, [[0x40000100, 7]]), page(9, 2, 1, [[0x40000200, 1]])];
  const client = samplerClient({ sampler: async () => pages.shift()! });
  await expect(client.read(7)).rejects.toThrow('the window changed');
});

test('a reply of another version is an error', async () => {
  await expect(samplerClient({ sampler: async () => new Uint8Array(8) }).state()).rejects.toThrow('malformed');
});

test('a window that the module closes in steps is asked again until its number changes', async () => {
  const pages = [page(7, 0, 0, []), page(7, 0, 0, []), page(8, 1, 0, [[0x40000100, 7]])];
  const client = samplerClient({ sampler: async () => pages.shift()! });
  expect(await client.read(7)).toMatchObject({ window: 8, rows: [{ addr: 0x40000100, count: 7 }] });
  expect(pages).toEqual([]);
  await expect(samplerClient({ sampler: async () => page(7, 0, 0, []) }).read(7)).rejects.toThrow('did not close');
});
