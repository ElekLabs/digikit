// The gate reads the base copy of a committed object through git; a large one must not read as a change.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { fileAtRef } from '../file-at-ref.mjs';
import { gateContext } from '../gate-context.mjs';

const dirs = [];
afterEach(() => dirs.splice(0).forEach((d) => rmSync(d, { recursive: true, force: true })));

const repoWith = (object) => {
  const root = mkdtempSync(join(tmpdir(), 'file-at-ref-'));
  dirs.push(root);
  const git = (...args) => execFileSync('git', args, { cwd: root, stdio: 'pipe' });
  git('init', '-q');
  writeFileSync(join(root, 'big.dko.json'), JSON.stringify(object));
  git('add', '.');
  git('-c', 'user.email=t@t', '-c', 'user.name=t', 'commit', '-q', '-m', 'base');
  return root;
};

describe('fileAtRef', () => {
  it('reads an object over 1 MiB and reports a source_sha256-only change as provenance only', () => {
    const sections = 'x'.repeat(1_200_000);
    const root = repoWith({ source_sha256: 'a', sections });
    writeFileSync(join(root, 'big.dko.json'), JSON.stringify({ source_sha256: 'b', sections }));
    expect(fileAtRef(root, 'HEAD', 'big.dko.json')?.length).toBeGreaterThan(1 << 20);
    expect(gateContext(root, 'HEAD').provenanceOnly('big.dko.json')).toBe(true);
  });

  it('is undefined for a path that is not at the ref and throws on any other git failure', () => {
    const root = repoWith({ source_sha256: 'a' });
    expect(fileAtRef(root, 'HEAD', 'missing.json')).toBeUndefined();
    expect(() => fileAtRef(root, 'no-such-ref', 'big.dko.json')).toThrow(/no-such-ref/);
  });
});
