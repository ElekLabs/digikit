// The data side of the desktop's default modules: the list comes from the device files and the modules' own module.toml; the wait for the runtime.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { DkError } from '@digi/dk-session';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import { createEdition } from '@digi/workbench-core/edition/edition.ts';
import { entries, summaryOf, supportsDevice, supportsIn, waitForRuntime } from '../src/default-modules-data.ts';

test('the developer edition lists digikit/debug then digikit/remote, each with the summary of its module.toml; the user edition lists none', () => {
  const developer = createEdition(() => 'developer', supportsDevice);
  for (const device of registry.runtimeIds) {
    const list = entries(developer, device);
    assert.deepEqual(
      list.map((e) => e.id),
      ['digikit/debug', 'digikit/remote'],
    );
    assert.match(list[0]!.summary, /log/);
    assert.match(list[1]!.summary, /USB MIDI/);
    assert.deepEqual(
      entries(
        createEdition(() => 'user', supportsDevice),
        device,
      ),
      [],
    );
  }
  assert.deepEqual(entries(developer, 'st1'), [], 'a device no module names gets none');
});

test('supportsIn: a module runs on the devices of its ports, on any with no ports, and an unknown module is left to the install', () => {
  const texts = ['[module]\nid = "x/one"\nports = ["dt2-1.17", "dn2-1.12"]\n', '[module]\nid = "x/any"\n'];
  assert.equal(supportsIn(texts, 'x/one', 'dn2'), true);
  assert.equal(supportsIn(texts, 'x/one', 'st'), false);
  assert.equal(supportsIn(texts, 'x/any', 'st'), true);
  assert.equal(supportsIn(texts, 'x/none', 'st'), true);
});

test('summaryOf finds a module by id and says nothing for an unknown one', () => {
  const texts = ['[module]\nid = "x/one"\nsummary = "One."\n', '[module]\nid = "x/two"\nsummary = "Two."\n'];
  assert.equal(summaryOf(texts, 'x/two'), 'Two.');
  assert.equal(summaryOf(texts, 'x/none'), '');
});

test('waitForRuntime asks again until a runtime answers, and gives up with the last reason', async () => {
  let t = 0;
  const now = () => t;
  const sleep = async (ms: number) => void (t += ms);
  const answers: (() => { runtime: number })[] = [
    () => {
      throw new Error('no reply from the device');
    },
    () => ({ runtime: 0 }),
    () => ({ runtime: 5 }),
  ];
  let i = 0;
  await waitForRuntime({ info: async () => answers[i++]!() as never }, { ms: 10_000, everyMs: 1000 }, sleep, now);
  assert.equal(i, 3);
  assert.equal(t, 2000);
  await assert.rejects(
    waitForRuntime(
      {
        info: async () => {
          throw new Error('no reply from the device');
        },
      },
      { ms: 3000, everyMs: 1000 },
      sleep,
      now,
    ),
    /does not answer INFO within 3 s \(no reply from the device\)/,
  );
  await assert.rejects(
    waitForRuntime(
      {
        info: async () => {
          throw new DkError({ error: 'cancelled', kind: 'cancelled' });
        },
      },
      { ms: 3000, everyMs: 1000 },
      sleep,
      now,
    ),
    DkError,
  );
});
