import assert from 'node:assert/strict';
import { test } from 'vitest';
import { functionBodies, neededInPackage } from '../src/package-callers.ts';
import { isShared, PACKAGE } from '../src/package-users.ts';

const source = `
#include <dk/x.h>
static void helper(const dk_canvas *c)
{
    /* dk_in_a_comment(c); */
    if (c) dk_text(c);
}
void dk_text(const dk_canvas *c) { if (c) c->text(c); }
void dk_row(const dk_canvas *c)
{
    for (int i = 0; i < 4; i++) { helper(c); }
}
void dk_thin(const dk_canvas *c) { dk_row(c); }
static inline int __attribute__((noinline)) dk_alone(int v) { if (v) return dk_alone(v - 1); return 0; }
`;
const exports = ['dk_text', 'dk_row', 'dk_thin', 'dk_alone', 'dk_in_a_comment', 'dk_rust_only'];

test('a function has its whole body, static and attributed ones too', () => {
  const functions = functionBodies(source);
  assert.deepEqual([...functions.keys()], ['helper', 'dk_text', 'dk_row', 'dk_thin', 'dk_alone']);
  assert.match(functions.get('dk_row')!, /^\{\s*for .*\{ helper\(c\); \}\s*\}$/s);
});

test('the package needs what its code calls, through its own functions, and a thin call', () => {
  // dk_text: dk_row calls it through helper; dk_row: dk_thin calls it; dk_thin: one call of an export.
  // A call of itself, a call in a comment and an export with no C are no use.
  assert.deepEqual([...neededInPackage(exports, functionBodies(source))].toSorted(), ['dk_row', 'dk_text', 'dk_thin']);
});

test('the package is a user that makes an export shared', () => {
  assert.equal(isShared([PACKAGE]), true);
  assert.equal(isShared(['tool/x/one']), false);
});
