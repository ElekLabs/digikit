// Reads and writes the safety-net record in the git common dir, and counts merges behind origin/main.
import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join, resolve } from 'node:path';
import { addRun, failureWarning, lastFullRun, parseRecord, staleness } from './record.mjs';

const git = (cwd, ...args) => {
  const r = spawnSync('git', args, { cwd, encoding: 'utf8' });
  return r.status === 0 ? r.stdout.trim() : undefined;
};

export const commonDir = (cwd = process.cwd()) => {
  const dir = git(cwd, 'rev-parse', '--git-common-dir');
  return dir ? resolve(cwd, dir) : undefined;
};

export const readRecord = (dir = commonDir()) => {
  try {
    return parseRecord(readFileSync(join(dir, 'safety-net.json'), 'utf8'));
  } catch {
    return parseRecord('');
  }
};

export const writeRun = (run, dir = commonDir()) => {
  const next = addRun(readRecord(dir), run);
  mkdirSync(dir, { recursive: true });
  const file = join(dir, 'safety-net.json');
  writeFileSync(`${file}.tmp`, `${JSON.stringify(next, null, 2)}\n`);
  renameSync(`${file}.tmp`, file);
  return next;
};

// First-parent commits of origin/main after `commit` (the PR merges); undefined when the commit is unknown here.
export const mergesBehind = (commit, cwd = process.cwd()) => {
  if (git(cwd, 'cat-file', '-t', commit) !== 'commit') return undefined;
  const base = git(cwd, 'merge-base', commit, 'origin/main');
  if (base === undefined) return undefined;
  const n = git(cwd, 'rev-list', '--count', '--first-parent', `${commit}..origin/main`);
  return n === undefined ? undefined : Number(n);
};

// The staleness line for a gate or status run in this clone, or undefined. Never throws: a warning is advice.
export const safetyNetWarning = (cwd = process.cwd(), now = Date.now()) => {
  try {
    const dir = commonDir(cwd);
    if (!dir) return undefined;
    const record = readRecord(dir);
    const last = lastFullRun(record);
    return (
      staleness({ record, now, mergesBehind: last ? mergesBehind(last.commit, cwd) : undefined }) ??
      failureWarning(record)
    );
  } catch {
    return undefined;
  }
};
