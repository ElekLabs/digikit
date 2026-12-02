// Key-slots check: the slot count of the platform's key subscribers, KEY_SUBSCRIBER_SLOTS of runtime/platform/input/src/cf/key_subscribers.h (the size of the flashed array
// `key_slots`), must be `[limits] key_subscribers` of every device file that gives one: that value is the capacity patchkit writes into the descriptor of the platform table
// `key_subscribers`, so a larger limit would name rows the array does not have. `node tools/nx/key-slots.mjs`.
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const HEADER = 'runtime/platform/input/src/cf/key_subscribers.h';

/** A C number: decimal or 0x hexadecimal, optional parentheses and minus sign, a `u` suffix. */
function number(word) {
  const m = /^\(?(-?)(0x[0-9a-f_]+|[0-9_]+)u?\)?$/i.exec(word.trim());
  if (!m) throw new Error(`not a number: ${word}`);
  const v = Number(m[2].replaceAll('_', ''));
  return m[1] ? -v : v;
}

const header = readFileSync(join(root, HEADER), 'utf8');
const bad = [];
const slots = /^#define KEY_SUBSCRIBER_SLOTS (\S+)/m.exec(header);
if (!slots) bad.push(`${HEADER}: KEY_SUBSCRIBER_SLOTS is not defined`);
else {
  for (const file of readdirSync(join(root, 'devices')).filter((f) => f.endsWith('.toml'))) {
    const limit = /^key_subscribers\s*=\s*(\d+)/m.exec(readFileSync(join(root, 'devices', file), 'utf8'));
    if (limit && Number(limit[1]) !== number(slots[1]))
      bad.push(`devices/${file}: key_subscribers is ${limit[1]} but KEY_SUBSCRIBER_SLOTS is ${slots[1]} in ${HEADER}`);
  }
}
if (bad.length) {
  console.error(`key-slots: ${bad.join('\n')}`);
  process.exit(1);
}
