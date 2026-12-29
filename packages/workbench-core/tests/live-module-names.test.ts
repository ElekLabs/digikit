// The module names of a running emulator: the load table comes from guest memory through the controller, and the names follow it.
import { expect, test } from 'vitest';
import { createModuleNames, guestPeek } from '../src/live/module-names.ts';

const SYMBOL = 0x4000_8000;

function emulator({ matches = true } = {}) {
  const memory = new Map<number, number>([[SYMBOL, 0x1122_3344]]);
  const asked: string[] = [];
  const rpc = {
    async call<T>(method: string, params: Record<string, unknown> = {}): Promise<T> {
      asked.push(method);
      if (method === 'runtime.maps') {
        const ship = JSON.stringify({ key: { device: 'dt2' } });
        return { matches, ship, symbols: { TABLE: SYMBOL } } as T;
      }
      const at = (word: number) => memory.get((params.addr as number) + 4 * word) ?? null;
      return { values: Array.from({ length: params.words as number }, (_, word) => at(word)) } as T;
    },
  };
  // the fake table is the longword at the symbol; its module is named after it
  const prof = {
    loadTable: (req: { snapshot?: Record<string, string>; next?: boolean }) => {
      if (!req.snapshot) return { reads: [{ symbol: 'TABLE', len: 4 }] };
      if (req.next) return { reads: [] };
      return { modules: [{ id: req.snapshot.TABLE }] };
    },
    addrLookup: (req: { loads: unknown; addrs: unknown[] }) => ({
      results: req.addrs.map(() => ({ layer: 'our', name: 'tick', module: JSON.stringify(req.loads) })),
    }),
  };
  return { memory, asked, rpc, prof };
}

test('guest memory is read as big-endian bytes, and only as many as asked', async () => {
  const { rpc, memory } = emulator();
  memory.set(SYMBOL + 4, 0x5566_7788);
  expect([...(await guestPeek(rpc)(SYMBOL, 6))]).toEqual([0x11, 0x22, 0x33, 0x44, 0x55, 0x66]);
  await expect(guestPeek(rpc)(SYMBOL + 8, 4)).rejects.toThrow('no memory');
});

test('the names follow the load table, and the image is asked for once', async () => {
  const { rpc, prof, memory, asked } = emulator();
  const read = createModuleNames({ rpc, prof: async () => prof as never, moduleMaps: async () => [] });
  const first = (await read())!;
  expect(await read()).toBe(first);
  memory.set(SYMBOL, 0x55);
  const second = (await read())!;
  expect(second.table).not.toBe(first.table);
  expect(second.resolve([1], false)[0]!.module).toContain('00000055');
  expect(asked.filter((m) => m === 'runtime.maps')).toHaveLength(1);
});

test('an image without its own map has no module names', async () => {
  const stale = emulator({ matches: false });
  const deps = (e: ReturnType<typeof emulator>) =>
    createModuleNames({ rpc: e.rpc, prof: async () => e.prof as never, moduleMaps: async () => [] });
  expect(await deps(stale)()).toBeUndefined();
});

test('where the load table cannot be read, the image’s own code is still named, and modules when it can', async () => {
  const { rpc, prof, memory } = emulator();
  memory.clear();
  const read = createModuleNames({ rpc, prof: async () => prof as never, moduleMaps: async () => [] });
  const alone = (await read())!;
  expect(alone.resolve([1], false)[0]).toMatchObject({ name: 'tick' });
  memory.set(SYMBOL, 0x55);
  expect((await read())!.table).not.toBe(alone.table);
});
