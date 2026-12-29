import { expect, test, vi } from 'vitest';
import type { FirmwareAddress, FirmwareLocated } from '@digi/workbench-core/host/firmware-index.ts';
import { createFunctionLocator } from '../../src/address/function-locator';

const release = 'a'.repeat(64);

const located = ({ cpu, address }: FirmwareAddress): FirmwareLocated => ({
  cpu,
  entry: address - 4,
  offset: 4,
  name: 'Demo',
  label: null,
  nameSource: 'declared',
  mark: 'sure',
  carriedFrom: null,
});

function index() {
  const locate = vi.fn((_release: string, addresses: FirmwareAddress[]) =>
    Promise.resolve(addresses.map((a) => (a.address < 0x100 ? null : located(a)))),
  );
  return locate;
}

test('the addresses of one turn are asked together, and an answer is kept', async () => {
  const locate = index();
  const locator = createFunctionLocator({ locate });
  const first = { cpu: 'cf' as const, addr: 0x200, release };
  const [a, b, c] = await Promise.all([
    locator.find(first),
    locator.find({ cpu: 'sharc', addr: 0x300, ret: true, release }),
    locator.find({ cpu: 'cf', addr: 0x10, release }),
  ]);
  expect(locate.mock.calls).toEqual([
    [
      release,
      [
        { cpu: 'coldfire', address: 0x200, ret: false },
        { cpu: 'sharc', address: 0x300, ret: true },
        { cpu: 'coldfire', address: 0x10, ret: false },
      ],
    ],
  ]);
  expect([a?.function.entry, b?.function.entry, c]).toEqual([0x1fc, 0x2fc, undefined]);
  await locator.find(first);
  expect(locate).toHaveBeenCalledOnce();
  locator.forget();
  await locator.find(first);
  expect(locate).toHaveBeenCalledTimes(2);
});

test('code that no database holds is not asked about', async () => {
  const locate = index();
  const locator = createFunctionLocator({ locate });
  await Promise.all([
    locator.find({ cpu: 'cf', addr: 0x200 }),
    locator.find({ cpu: 'peer', addr: 0x200, release }),
    locator.find({ cpu: 'cf', addr: 0x200, release, module: 'test/gain' }),
  ]);
  expect(locate).not.toHaveBeenCalled();
});

test('a question that fails is asked again, and other database files are asked afresh', async () => {
  const locate = index();
  locate.mockRejectedValueOnce(new Error('busy'));
  let revision = 1;
  const locator = createFunctionLocator({ locate, revision: () => revision });
  const code = { cpu: 'cf' as const, addr: 0x200, release };
  expect(await locator.find(code)).toBeUndefined();
  expect(await locator.find(code)).toBeDefined();
  revision = 2;
  await locator.find(code);
  expect(locate).toHaveBeenCalledTimes(3);
});
