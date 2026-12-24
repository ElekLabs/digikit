import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { FileHashes, SAFE_MARGIN_MS, readFileSha } from '../src/card/file-hashes.ts';

const sha = (text: string): string => createHash('sha256').update(text).digest('hex');

describe('FileHashes', () => {
  let dir: string;
  let file: string;
  let reads: number;
  let now: number;
  let hashes: FileHashes;
  const setMtime = (ms: number): void => fs.utimesSync(file, ms / 1000, ms / 1000);
  const write = (text: string, mtimeMs: number): void => {
    fs.writeFileSync(file, text);
    setMtime(mtimeMs);
  };

  beforeEach(() => {
    dir = fs.mkdtempSync(path.join(os.tmpdir(), 'file-hashes-'));
    file = path.join(dir, 'f.bin');
    reads = 0;
    now = 1_000_000_000_000;
    hashes = new FileHashes(
      (f) => {
        reads++;
        return readFileSha(f);
      },
      () => now,
    );
  });
  afterEach(() => fs.rmSync(dir, { recursive: true, force: true }));

  it('gives the new hash for a same-length rewrite with the same mtime, made just now', () => {
    write('aaaa', now - 100);
    expect(hashes.sha(file)).toBe(sha('aaaa'));
    write('bbbb', now - 100);
    expect(hashes.sha(file)).toBe(sha('bbbb'));
    expect(reads).toBe(2);
  });

  it('reads an old file once', () => {
    write('aaaa', now - SAFE_MARGIN_MS - 1000);
    expect(hashes.sha(file)).toBe(sha('aaaa'));
    expect(hashes.sha(file)).toBe(sha('aaaa'));
    expect(reads).toBe(1);
  });

  it('remembers a file once it has aged past the margin', () => {
    write('aaaa', now - 100);
    hashes.sha(file);
    hashes.sha(file);
    expect(reads).toBe(2);
    now += SAFE_MARGIN_MS;
    hashes.sha(file);
    hashes.sha(file);
    expect(reads).toBe(3);
  });

  it('does not remember a file whose mtime is in the future', () => {
    write('aaaa', now + 60_000);
    hashes.sha(file);
    hashes.sha(file);
    expect(reads).toBe(2);
  });
});
