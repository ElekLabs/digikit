import { createEffect, createRoot, createSignal } from 'solid-js';
import { expect, test, vi } from 'vitest';
import type { CodeAddress } from '@digi/dk-session/code-address';
import type { FirmwareAddress, FirmwareLocation } from '@digi/workbench-core/host/firmware-index.ts';
import { createFunctionLocator, type FunctionLocator, type Resolution } from '../../src/address/function-locator';

const release = 'a'.repeat(64);

const answer = ({ cpu, address }: FirmwareAddress): FirmwareLocation =>
  address < 0x100
    ? { state: 'unknown' }
    : {
        state: 'found',
        cpu,
        entry: address - 4,
        offset: 4,
        name: 'Demo',
        label: null,
        nameSource: 'declared',
        mark: 'sure',
        carriedFrom: null,
      };

const index = () => vi.fn((_release: string, addresses: FirmwareAddress[]) => Promise.resolve(addresses.map(answer)));

/** The states a link would show, once the answer is there. */
async function states(locator: FunctionLocator, code: CodeAddress) {
  const seen: Resolution[] = [];
  locator.resolve(code, (next) => seen.push(next));
  await new Promise((done) => setTimeout(done));
  return seen.map((next) => next.state);
}

test('the addresses of one turn are asked together, and an answer is kept', async () => {
  const locate = index();
  const locator = createFunctionLocator({ locate });
  const first = { cpu: 'cf' as const, addr: 0x200, release };
  const all = await Promise.all([
    states(locator, first),
    states(locator, { cpu: 'sharc', addr: 0x300, ret: true, release }),
    states(locator, { cpu: 'cf', addr: 0x10, release }),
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
  expect(all).toEqual([
    ['asking', 'found'],
    ['asking', 'found'],
    ['asking', 'unknown'],
  ]);
  await states(locator, first);
  expect(locate).toHaveBeenCalledOnce();
  locator.forget();
  await states(locator, first);
  expect(locate).toHaveBeenCalledTimes(2);
});

test('code that no database holds is not asked about', async () => {
  const locate = index();
  const locator = createFunctionLocator({ locate });
  for (const code of [
    { cpu: 'cf' as const, addr: 0x200 },
    { cpu: 'peer' as const, addr: 0x200, release },
    { cpu: 'cf' as const, addr: 0x200, release, module: 'test/gain' },
  ])
    expect(await states(locator, code)).toEqual(['not-asked']);
  expect(locate).not.toHaveBeenCalled();
});

test('a question that fails is asked again, and other database files are asked afresh', async () => {
  const locate = index();
  locate.mockRejectedValueOnce(new Error('busy'));
  let revision = 1;
  const locator = createFunctionLocator({ locate, revision: () => revision });
  const code = { cpu: 'cf' as const, addr: 0x200, release };
  expect(await states(locator, code)).toEqual(['asking', 'not-asked']);
  expect(await states(locator, code)).toEqual(['asking', 'found']);
  revision = 2;
  await states(locator, code);
  expect(locate).toHaveBeenCalledTimes(3);
});

test('who resolves in an effect resolves again after a build or another choice of files', async () => {
  const locate = index();
  const [revision, setRevision] = createSignal(1);
  const locator = createFunctionLocator({ locate, revision });
  const seen: Resolution['state'][] = [];
  const dispose = createRoot((done) => {
    createEffect(() => locator.resolve({ cpu: 'cf', addr: 0x200, release }, ({ state }) => seen.push(state)));
    return done;
  });
  const settle = () => new Promise((done) => setTimeout(done));
  await settle();
  locator.forget();
  await settle();
  setRevision(2);
  await settle();
  expect(locate).toHaveBeenCalledTimes(3);
  expect(seen).toEqual(['asking', 'found', 'asking', 'found', 'asking', 'found']);
  dispose();
});
