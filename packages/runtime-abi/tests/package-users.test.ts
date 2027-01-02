import assert from 'node:assert/strict';
import { test } from 'vitest';
import { packageUseProblems, type PackageUse } from '../src/package-users.ts';

const use = (users: Record<string, string[]>, exceptions: PackageUse['exceptions'] = []): PackageUse => ({
  exports: Object.keys(users),
  users: new Map(Object.entries(users)),
  exceptions,
});

test('an export is shared when the menu calls it or users of two kinds do', () => {
  assert.deepEqual(
    packageUseProblems(
      use({ dk_a: ['menu'], dk_b: ['machine/x/one', 'tool/x/two'], dk_c: ['tool/x/two', 'service/lfo'] }),
    ),
    [],
  );
});

test('an export of one kind of user or of none is refused with its users', () => {
  const problems = packageUseProblems(use({ dk_a: ['machine/x/one', 'machine/x/two'], dk_b: [] }));
  assert.equal(problems.length, 2);
  assert.match(problems[0]!, /^dk_a: .* only machine\/x\/one, machine\/x\/two\./);
  assert.match(problems[1]!, /^dk_b: .* to no module or service\./);
});

test('an exception with a reason holds, and one that nothing needs is refused', () => {
  const held = use({ dk_a: ['tool/x/one'] }, [{ reason: 'flashed link', names: ['dk_a'] }]);
  assert.deepEqual(packageUseProblems(held), []);
  const stale = use({ dk_a: ['menu'] }, [{ reason: 'why', names: ['dk_a', 'dk_gone'] }]);
  assert.deepEqual(
    packageUseProblems(stale).map((p) => p.split(',')[0]),
    ['dk_a: excepted', 'dk_gone: excepted'],
  );
});

test('an exception needs a reason and names each export once', () => {
  const problems = packageUseProblems(
    use({ dk_a: [] }, [
      { reason: ' ', names: ['dk_a'] },
      { reason: 'why', names: ['dk_a'] },
    ]),
  );
  assert.deepEqual(problems, ['an exception without a reason: dk_a', 'dk_a: excepted twice']);
});
