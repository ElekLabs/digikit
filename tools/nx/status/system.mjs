// The real outside reads of the report: the process table, the files, the CPU samples and the worktrees.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { budget, coreCounts, reserve, workCores } from '../resources.mjs';
import { mergesBehind } from '../safety-net/store.mjs';
import { busyShare } from './machine.mjs';
import { parseWorktreeBranches } from './mergelane.mjs';
import { isClaudeSession, parseLsofCwd, parsePs, parsePsEnv, subtree, wantsCwd } from './processes.mjs';

const SHELL = /^(\/bin\/|\/usr\/bin\/)?(zsh|bash|sh)(\s|$)/;

const git = (...args) => {
  const done = spawnSync('git', args, { encoding: 'utf8' });
  return done.status === 0 ? done.stdout.trim() : undefined;
};

export const alive = (pid) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error.code === 'EPERM';
  }
};

export const realIo = {
  readdir: (dir) => {
    try {
      return fs.readdirSync(dir);
    } catch {
      return undefined;
    }
  },
  read: (file) => {
    try {
      return fs.readFileSync(file, 'utf8');
    } catch {
      return undefined;
    }
  },
  // The last `bytes` of a file (a growing JSON-lines log).
  tail: (file, bytes) => {
    let fd;
    try {
      fd = fs.openSync(file, 'r');
      const size = fs.fstatSync(fd).size;
      const length = Math.min(size, bytes);
      const buf = Buffer.alloc(length);
      fs.readSync(fd, buf, 0, length, size - length);
      return buf.toString('utf8');
    } catch {
      return undefined;
    } finally {
      if (fd !== undefined) fs.closeSync(fd);
    }
  },
  alive,
};

// Root paths of the worktrees of this clone.
export const listWorktrees = () =>
  (git('worktree', 'list', '--porcelain') ?? '')
    .split('\n')
    .filter((line) => line.startsWith('worktree '))
    .map((line) => line.slice(9));

// Worktrees with their branches (the merge gate's lane is found by the PR's head branch).
export const listWorktreeBranches = () => parseWorktreeBranches(git('worktree', 'list', '--porcelain') ?? '');

// Head branch of a PR (`gh pr view`), undefined when gh is missing or fails.
export const ghHeadRef = (pr) => {
  const done = spawnSync('gh', ['pr', 'view', String(pr), '--json', 'headRefName', '-q', '.headRefName'], {
    encoding: 'utf8',
    timeout: 8000,
  });
  return done.status === 0 && done.stdout.trim() ? done.stdout.trim() : undefined;
};

// Working directories of the pids not in `cache` yet (a process keeps its cwd for the cases we read), one batched lsof.
// Pids that left the process table are dropped from the cache.
export const resolveCwds = (procs, cache = {}, run = lsof) => {
  // Launcher roots and claude sessions, and the shells below a session (their directory is where its work runs).
  const sessions = procs.filter(isClaudeSession).map((p) => p.pid);
  const below = new Set(sessions.flatMap((pid) => subtree(procs, pid).map((p) => p.pid)));
  const wanted = procs.filter((p) => wantsCwd(p) || (below.has(p.pid) && SHELL.test(p.command))).map((p) => p.pid);
  const next = Object.fromEntries(wanted.filter((pid) => cache[pid] !== undefined).map((pid) => [pid, cache[pid]]));
  const missing = wanted.filter((pid) => next[pid] === undefined);
  return missing.length === 0 ? next : { ...next, ...parseLsofCwd(run(missing)) };
};

const lsof = (pids) =>
  spawnSync('lsof', ['-a', '-d', 'cwd', '-p', pids.join(','), '-Fn'], { encoding: 'utf8', maxBuffer: 16 << 20 })
    .stdout ?? '';

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// `sampleMs` apart: two CPU samples give the busy share.
// `cwds`, `extra`: the previous result's, so lsof only asks for new pids and the cheap ticks reuse the environment read; `lsof: false` asks for none (the sampler's
// cheap ticks).
export const collectDeps = async (
  sampleMs = 500,
  { cwds: cwdCache = {}, extra: extraCache = {}, titles, lsof: askLsof = true } = {},
) => {
  const before = os.cpus();
  const ps = spawnSync('ps', ['-Ao', 'pid,ppid,pcpu,rss,etime,command'], {
    encoding: 'utf8',
    maxBuffer: 64 << 20,
  }).stdout;
  // The terminal and Nx task of every process, from the environment: read with the cwds (the cheap ticks reuse it).
  const psEnv = askLsof
    ? spawnSync('ps', ['eww', '-Ao', 'pid,tty,command'], { encoding: 'utf8', maxBuffer: 128 << 20 }).stdout
    : undefined;
  await sleep(sampleMs);
  const cores = coreCounts();
  const common = git('rev-parse', '--git-common-dir');
  const commonDir = common ? path.resolve(common) : undefined;
  return {
    io: realIo,
    now: Date.now(),
    ps,
    self: process.pid,
    worktrees: listWorktrees(),
    titles:
      titles?.get(
        parsePs(ps)
          .filter(isClaudeSession)
          .map((p) => p.pid),
        Date.now(),
      ) ?? {},
    extra: psEnv === undefined ? extraCache : parsePsEnv(psEnv),
    cwds: resolveCwds(parsePs(ps), cwdCache, askLsof ? lsof : () => ''),
    commonDir,
    mergesBehind: (commit) => mergesBehind(commit),
    statusDir: path.join(commonDir ? path.dirname(commonDir) : '.', 'out', 'status'),
    slotDir: process.env.DIGI_EMU_SLOT_DIR ?? path.join(commonDir ?? '.git', 'emu-slots'),
    // benchlock keeps its holders in the main checkout.
    benchDir: path.join(commonDir ? path.dirname(commonDir) : '.', 'out', '.benchlock.d'),
    cores,
    load: os.loadavg()[0],
    busy: busyShare(before, os.cpus(), cores),
    capacity: budget(workCores(), process.env.DIGI_BUDGET).budget,
    reserve: reserve(),
  };
};

// The real reads behind SessionTitles: the session id from `~/.claude/sessions/<pid>.json`, the transcript found by id in
// `~/.claude/projects/*/`, and bounded slices of it.
const claudeDir = path.join(os.homedir(), '.claude');
const transcriptPath = (id) => {
  if (!/^[0-9a-f-]{36}$/.test(id)) return undefined;
  const projects = path.join(claudeDir, 'projects');
  for (const dir of realIo.readdir(projects) ?? []) {
    const file = path.join(projects, dir, `${id}.jsonl`);
    if (fs.existsSync(file)) return file;
  }
  return undefined;
};
const slice = (id, bytes, fromEnd) => {
  const file = transcriptPath(id);
  if (!file) return undefined;
  let fd;
  try {
    fd = fs.openSync(file, 'r');
    const size = fs.fstatSync(fd).size;
    const length = Math.min(size, bytes);
    const buf = Buffer.alloc(length);
    fs.readSync(fd, buf, 0, length, fromEnd ? size - length : 0);
    return buf.toString('utf8');
  } catch {
    return undefined;
  } finally {
    if (fd !== undefined) fs.closeSync(fd);
  }
};
export const titleIo = {
  sessionId: (pid) => {
    try {
      return JSON.parse(fs.readFileSync(path.join(claudeDir, 'sessions', `${pid}.json`), 'utf8')).sessionId;
    } catch {
      return undefined;
    }
  },
  tail: (id, bytes) => slice(id, bytes, true),
  head: (id, bytes) => slice(id, bytes, false),
};
