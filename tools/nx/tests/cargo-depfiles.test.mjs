import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { checkCrate, checkRuntimeTests, clippyProblems } from '../cargo-depfiles.mjs';

// A made-up target dir that holds the dep-info of this build and of another one, which read a file that is no input.
const repo = resolve(import.meta.dirname, '../../..');
const UNDECLARED = 'tools/nx/gate.mjs';
let deps;

const depFile = (name, ...files) => {
  writeFileSync(join(deps, `${name}.d`), `${join(deps, name)}: ${files.map((f) => join(repo, f)).join(' ')}\n`);
};
const unit = (dir, name, hash) =>
  JSON.stringify({
    reason: 'compiler-artifact',
    package_id: `path+${pathToFileURL(join(repo, dir))}#0.1.0`,
    target: { name, kind: ['lib'] },
    filenames: [join(deps, `lib${name}-${hash}.rlib`), join(deps, `lib${name}-${hash}.rmeta`)],
  });

beforeAll(() => {
  deps = join(mkdtempSync(join(tmpdir(), 'depfiles-')), 'debug/deps');
  mkdirSync(deps, { recursive: true });
});
afterAll(() => rmSync(resolve(deps, '../..'), { recursive: true, force: true }));

describe.each([
  ['runtime tests', 'runtime/core/src/rs', 'dkrt', checkRuntimeTests],
  ['hermetic crate', 'packages/dkheader', 'dkheader', (messages) => checkCrate('dkheader', 'tests', messages)],
])('input check of the %s', (_, dir, name, check) => {
  beforeAll(() => {
    depFile(`${name}-new`, `${dir}/src/lib.rs`);
    depFile(`${name}-old`, `${dir}/src/lib.rs`, UNDECLARED);
  });

  it('judges only the units of this build', () => {
    expect(check(unit(dir, name, 'new'))).toEqual([]);
  });

  it('fails an undeclared read of this build', () => {
    expect(check(unit(dir, name, 'old')).join()).toContain(`reads ${UNDECLARED}, not an input`);
  });

  it('reads an uplifted binary through the hashed file of the same bytes', () => {
    const bin = resolve(deps, '../tool');
    writeFileSync(bin, 'new');
    for (const [hash, bytes] of [
      ['0000000000000001', 'new'],
      ['0000000000000002', 'old'],
    ]) {
      writeFileSync(join(deps, `tool-${hash}`), bytes);
      depFile(`tool-${hash}`, `${dir}/src/lib.rs`, ...(bytes === 'old' ? [UNDECLARED] : []));
    }
    const message = { ...JSON.parse(unit(dir, name, 'x')), filenames: [bin], executable: bin };
    expect(check(JSON.stringify(message))).toEqual([]);
  });

  it('reads the hashed file of an uplifted binary beside the one cargo wrote for it', () => {
    const bin = resolve(deps, '../helper');
    writeFileSync(bin, 'bytes');
    writeFileSync(join(deps, 'helper-0000000000000003'), 'bytes');
    writeFileSync(`${bin}.d`, `${bin}: ${join(repo, dir, 'src/lib.rs')}\n`);
    depFile('helper-0000000000000003', `${dir}/src/lib.rs`, UNDECLARED);
    const message = { ...JSON.parse(unit(dir, name, 'x')), filenames: [bin], executable: bin };
    expect(check(JSON.stringify(message)).join()).toContain(`reads ${UNDECLARED}, not an input`);
  });

  it('fails a unit that left no dep-info', () => {
    expect(check(unit(dir, name, 'gone')).join()).toContain('no dep-info for this build');
  });
});

it('fails a clippy run that did not complete, whatever it read', () => {
  expect(clippyProblems('dkheader', { incomplete: true, stdout: '' }).join()).toContain('needs a run that completed');
});
