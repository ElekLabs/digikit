import { expect, test } from 'vitest';
import { keyKindOf, snapshotKey } from '../src/emulator/snapshot-key.ts';

const daemonKey = 'd'.repeat(64);
const guestKey = 'a'.repeat(64);

test('guest key and format present: the store follows them, not the daemon build', () => {
  const a = snapshotKey({ daemonKey, guestKey, format: 1 });
  expect(a).not.toBe(daemonKey);
  expect(snapshotKey({ daemonKey: 'e'.repeat(64), guestKey, format: 1 })).toBe(a);
});

test('either missing: the daemon key, as before', () => {
  expect(snapshotKey({ daemonKey, guestKey })).toBe(daemonKey);
  expect(snapshotKey({ daemonKey, format: 1 })).toBe(daemonKey);
  expect(snapshotKey({ daemonKey, guestKey: '', format: 1 })).toBe(daemonKey);
});

test('a different format or guest key is a different store', () => {
  const base = snapshotKey({ daemonKey, guestKey, format: 1 });
  expect(snapshotKey({ daemonKey, guestKey, format: 2 })).not.toBe(base);
  expect(snapshotKey({ daemonKey, guestKey: 'b'.repeat(64), format: 1 })).not.toBe(base);
});

test('DIGI_DAEMON_KEY=full keys the store on the full key, apart from the guest-keyed store', () => {
  expect(keyKindOf({ DIGI_DAEMON_KEY: 'full' })).toBe('full');
  expect(keyKindOf({})).toBe('guest');
  const guest = snapshotKey({ daemonKey, guestKey, format: 1, kind: 'guest' });
  const full = snapshotKey({ daemonKey, guestKey: 'c'.repeat(64), format: 1, kind: 'full' });
  expect(full).not.toBe(guest);
  // the same string under either kind never shares a store
  expect(snapshotKey({ daemonKey, guestKey, format: 1, kind: 'full' })).not.toBe(guest);
});
