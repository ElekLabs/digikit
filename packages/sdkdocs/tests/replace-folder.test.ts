import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { replaceFolder } from '../src/index.ts';

let root: string;
let target: string;
beforeEach(() => {
  root = mkdtempSync(path.join(tmpdir(), 'sdkdocs-swap-'));
  target = path.join(root, 'docs');
  mkdirSync(target);
  writeFileSync(path.join(target, 'old.md'), 'old');
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

const pages = ['a.md', 'b.md'];
const write = (dir: string) => {
  for (const page of pages) writeFileSync(path.join(dir, page), page);
};
const fill = async (dir: string) => {
  write(dir);
  return true;
};

describe('replaceFolder', () => {
  it('leaves the old folder and nothing else when the check or the write fails', async () => {
    expect(await replaceFolder(target, async () => false)).toBe(false);
    const broken = async (dir: string) => {
      write(dir);
      throw new Error('disk full');
    };
    await expect(replaceFolder(target, broken)).rejects.toThrow('disk full');
    expect(readdirSync(root)).toEqual(['docs']);
    expect(readdirSync(target)).toEqual(['old.md']);
  });

  it('puts the old folder back when the new one cannot move in', async () => {
    const rename = (from: string, to: string) => {
      if (to === target && !from.endsWith('.old')) throw Object.assign(new Error('denied'), { code: 'EACCES' });
      renameSync(from, to);
    };
    await expect(replaceFolder(target, fill, rename)).rejects.toThrow('denied');
    expect(readdirSync(root)).toEqual(['docs']);
    expect(readdirSync(target)).toEqual(['old.md']);
  });

  it('ends complete for two calls at once', async () => {
    expect(await Promise.all([replaceFolder(target, fill), replaceFolder(target, fill)])).toEqual([true, true]);
    expect(readdirSync(root)).toEqual(['docs']);
    expect(readdirSync(target)).toEqual(pages);
  });

  it('keeps the folder that another run moved in between the two renames', async () => {
    const rename = (from: string, to: string) => {
      if (to === target) {
        mkdirSync(target);
        writeFileSync(path.join(target, 'other.md'), 'other');
      }
      renameSync(from, to);
    };
    expect(await replaceFolder(target, fill, rename)).toBe(true);
    expect(readdirSync(root)).toEqual(['docs']);
    expect(readFileSync(path.join(target, 'other.md'), 'utf8')).toBe('other');
  });

  it('removes what a dead run left and keeps the folder of a live one', async () => {
    const dead = path.join(root, '.docs.tmp-2147483646-x');
    const live = path.join(root, `.docs.tmp-${process.ppid}-x`);
    mkdirSync(dead);
    mkdirSync(live);
    await replaceFolder(target, fill);
    expect([existsSync(dead), existsSync(live)]).toEqual([false, true]);
  });
});
