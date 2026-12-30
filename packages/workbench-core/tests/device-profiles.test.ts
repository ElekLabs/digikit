import assert from 'node:assert/strict';
import { test } from 'vitest';
import { deviceOfInfoPort, deviceOfPort, deviceProfiles, profileOf, registry } from '../src/data/device-profiles.ts';

test('firmware INFO ports contain a known device id with an optional version', () => {
  const [device] = registry.devices;
  assert.ok(device);
  assert.equal(deviceOfInfoPort(device.id), device.id);
  assert.equal(deviceOfInfoPort(`${device.id}-1.2`), device.id);
  assert.equal(deviceOfInfoPort('other'), undefined);

  const midiPort = `Elektron ${device.name}`;
  assert.equal(deviceOfPort(midiPort), device.id);
  assert.equal(deviceOfInfoPort(midiPort), undefined);
});

test('profileOf names a device that is not in the registry, and does not take inherited keys for one', () => {
  const [device] = registry.devices;
  assert.ok(device);
  assert.equal(profileOf(device.id), deviceProfiles[device.id]);
  assert.throws(() => profileOf('nonesuch'), /no device profile for 'nonesuch'/);
  assert.throws(() => profileOf('toString'), /no device profile for 'toString'/);
});
