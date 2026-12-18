// The data side of the desktop's default modules: the list comes from the device files and the modules' own module.toml.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import { createEdition } from '@digi/workbench-core/edition/edition.ts';
import { entries, summaryOf, supportsDevice, supportsIn } from '../../src/modules/default-modules-data.ts';

test('the developer edition lists digikit/debug then digikit/remote, each with the summary of its module.toml; the user edition lists none', () => {
  const developer = createEdition('developer', supportsDevice);
  for (const device of registry.runtimeIds) {
    const list = entries(developer, device);
    assert.deepEqual(
      list.map((e) => e.id),
      ['digikit/debug', 'digikit/remote'],
    );
    assert.match(list[0]!.summary, /log/);
    assert.match(list[1]!.summary, /USB MIDI/);
    assert.deepEqual(entries(createEdition('user', supportsDevice), device), []);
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
