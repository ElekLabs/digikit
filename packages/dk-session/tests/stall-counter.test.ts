import assert from 'node:assert/strict';
import { test } from 'vitest';
import { StallCounter } from '@digi/dk-session';

test('a run of equal looks counts up; a change and an idle period start it again', () => {
  const looks = new StallCounter();
  assert.equal(looks.look('a'), 0); // the baseline
  assert.equal(looks.look('a'), 1);
  assert.equal(looks.look('a'), 2);
  assert.equal(looks.look('b'), 0);
  assert.equal(looks.look('b'), 1);
  looks.idle();
  assert.equal(looks.stalled, 0);
  assert.equal(looks.look('b'), 1); // idle keeps the key: only time without a change counts
});
