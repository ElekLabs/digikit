import { execFile, spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { promisify } from 'node:util';
import { supervisor } from '@digi/control-client';
import { repoRoot } from '../firmware-inputs.ts';
import { moduleArtifact } from '../rig/module-artifact.ts';

/** Whether the Nx pack of the debug module has left its package for DEVICE. */
function packed(device: 'dn2' | 'dt2'): boolean {
  try {
    moduleArtifact(device, 'digikit/debug');
    return true;
  } catch {
    return false;
  }
}

const git = promisify(execFile);

/** The module every card has: the prelude has Nx pack it (cached), so a call does not pack it again. */
const DEBUG_PROJECT = 'digikit/debug';

/**
 * What dk:dev needs built before it starts: the patchkit binary and its port files, the plusdrive formatter, the system package, the emulator daemons (the SHARC ones and the no-DSP one the Syntakt runs),
 * patchkit.wasm (the header decoder that names the store path of every module file of the card) and the pack of the debug module (every card has it). One Nx run (one startup of the graph, the tasks in
 * parallel, each a cache hit when current, except `daemon-nodsp`, an incremental cargo build). The targets name exactly these seven tasks: no other project of the list has a target of these names
 * (`daemon-nodsp` is `digi-control`'s alone).
 */
export const PRELUDE_ARGS = [
  'run-many',
  '-t',
  'cli,ports,package,daemons,daemon-nodsp,wasm,pack',
  '-p',
  `patchkit,plusdrive-format,core/runtime,digi-control,${DEBUG_PROJECT}`,
] as const;

/** Where a change cannot touch any task of the prelude: content modules (dk:dev builds the module it loads itself), tests, TypeScript packages and apps, docs. */
const UNAFFECTED = [
  /^modules\/(?!tool\/digikit\/debug\/)/,
  /^tests\//,
  /^docs\//,
  /^apps\//,
  /^out\//,
  /^packages\/(test-support|dk-session|workbench-core|control-client|target|signal|module-ui)\//,
  /\.md$/,
];

export const unaffected = (file: string): boolean => UNAFFECTED.some((re) => re.test(file));

/** What the working tree was when the prelude last finished: the commit and the files that differed from it (path to size and mtime, or `gone`). */
export interface PreludeStamp {
  head: string;
  dirty: Record<string, string>;
}

/** Every path that differs between the stamp and the tree now: the files of the commits since, and the dirty files whose size or mtime changed (or that appeared or went). */
export function changedSince(stamp: PreludeStamp, now: PreludeStamp, committed: readonly string[]): string[] {
  const changed = new Set(committed);
  for (const file of new Set([...Object.keys(stamp.dirty), ...Object.keys(now.dirty)]))
    if ((stamp.dirty[file] ?? 'clean') !== (now.dirty[file] ?? 'clean')) changed.add(file);
  return [...changed].toSorted();
}

/** The decision: run the Nx prelude, or skip it because nothing it builds can have changed since it last finished. */
export function preludeDecision(
  stamp: PreludeStamp | undefined,
  changed: readonly string[],
  outputsPresent: boolean,
): { run: boolean; why: string } {
  if (!stamp) return { run: true, why: 'no earlier prelude in this checkout' };
  if (!outputsPresent) return { run: true, why: 'its outputs are missing' };
  const affecting = changed.filter((file) => !unaffected(file));
  if (affecting.length)
    return {
      run: true,
      why: `${affecting[0]}${affecting.length > 1 ? ` and ${affecting.length - 1} more` : ''} changed`,
    };
  return {
    run: false,
    why: `${changed.length} changed file${changed.length === 1 ? '' : 's'}, none that it builds from`,
  };
}

/** What the prelude does to the world; the tests give fakes. */
export interface PreludeIo {
  readStamp(): PreludeStamp | undefined;
  writeStamp(stamp: PreludeStamp): void;
  /** The tree now, and the files committed since HEAD OLD (empty when OLD is the head). */
  tree(): Promise<PreludeStamp>;
  committedSince(head: string, now: string): Promise<string[]>;
  outputsPresent(): boolean;
  /** Run the Nx prelude; resolves with its exit code. */
  nx(): Promise<number>;
  log(line: string): void;
}

/** Bring the prelude outputs current, or say why they already are. Throws when Nx fails. */
export async function runPrelude(io: PreludeIo, force = false): Promise<void> {
  const stamp = io.readStamp();
  const now = await io.tree();
  const changed = stamp ? changedSince(stamp, now, await io.committedSince(stamp.head, now.head)) : [];
  const decision = force
    ? { run: true, why: 'DK_DEV_PRELUDE=full' }
    : preludeDecision(stamp, changed, io.outputsPresent());
  if (!decision.run) {
    io.log(`dk:dev: prelude skipped (${decision.why})`);
    return;
  }
  io.log(`dk:dev: prelude (${decision.why})`);
  const code = await io.nx();
  if (code !== 0) throw new Error(`the prelude failed (nx exited ${code}): fix it, or see the Nx log above`);
  io.writeStamp(await io.tree());
}

/** The paths of `git status` (modified, added, untracked, deleted) with a signature each. */
async function dirtyFiles(root: string): Promise<Record<string, string>> {
  const { stdout } = await git('git', ['status', '--porcelain=v1', '-z', '-uall'], { cwd: root, maxBuffer: 64 << 20 });
  const out: Record<string, string> = {};
  const entries = stdout.split('\0').filter(Boolean);
  for (let i = 0; i < entries.length; i++) {
    const status = entries[i]!.slice(0, 2);
    const file = entries[i]!.slice(3);
    if (status.includes('R') || status.includes('C')) i += 1; // the next entry is the source path
    try {
      const st = fs.statSync(path.join(root, file));
      out[file] = `${st.size}:${st.mtimeMs}`;
    } catch {
      out[file] = 'gone';
    }
  }
  return out;
}

const stampFile = (root: string): string => path.join(root, 'dist/dk-dev-prelude.json');

/** The real effects: git for the tree, the stamp in dist/ (it belongs to one worktree, while out/ is shared, so the stamp sits with the outputs it describes), the Nx launcher as a child with the terminal. */
export function realPreludeIo(root: string = repoRoot()): PreludeIo {
  return {
    readStamp() {
      try {
        const s = JSON.parse(fs.readFileSync(stampFile(root), 'utf8')) as Partial<PreludeStamp>;
        return typeof s.head === 'string' && s.dirty ? (s as PreludeStamp) : undefined;
      } catch {
        return undefined;
      }
    },
    writeStamp(stamp) {
      fs.mkdirSync(path.dirname(stampFile(root)), { recursive: true });
      fs.writeFileSync(stampFile(root), JSON.stringify(stamp));
    },
    async tree() {
      const { stdout } = await git('git', ['rev-parse', 'HEAD'], { cwd: root });
      return { head: stdout.trim(), dirty: await dirtyFiles(root) };
    },
    async committedSince(head, now) {
      if (head === now) return [];
      try {
        const { stdout } = await git('git', ['diff', '--name-only', '-z', head, now], {
          cwd: root,
          maxBuffer: 64 << 20,
        });
        return stdout.split('\0').filter(Boolean);
      } catch {
        return ['(history changed)']; // the stamped commit is gone: not provably unaffected
      }
    },
    outputsPresent: () =>
      ['dist/daemons.json', 'dist/bin/digi-emud-nodsp', 'apps/web/public/patchkit.wasm'].every((f) =>
        fs.existsSync(path.join(root, f)),
      ) &&
      packed('dn2') &&
      packed('dt2'),
    async nx() {
      const child = spawn('node', ['tools/nx/nx.mjs', ...PRELUDE_ARGS], { cwd: root, stdio: 'inherit' });
      const info = await supervisor.exited(child);
      return info.code ?? 1;
    },
    log: (line) => console.error(line),
  };
}
