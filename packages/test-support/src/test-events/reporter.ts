import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { basename, dirname, join, relative, resolve } from 'node:path';
import type { Reporter, TestCase, TestModule } from 'vitest/node';
import { META_FILE_DSP, type DspUsage } from './dsp-usage.ts';
import { emptyRuns } from './empty-run.ts';
import { setupOnly } from '../rig/setup-only.ts';
import {
  buildRecord,
  errorText,
  planRecord,
  startRecord,
  suiteErrorRecord,
  taskOfEnv,
  unattributedRecord,
  type RunContext,
} from './record.ts';
import { pruneIfDue } from './prune.ts';
import { ProgressTracker } from './progress.ts';
import { EventWriter, eventsFile, progressFile } from './writer.ts';
import { errorText as caughtText } from '@digi/error-text';

/** The worktree root above `from`: the nearest directory with a `.git` entry (a file in a worktree). */
export function worktreeRoot(from: string): string {
  let dir = resolve(from);
  while (!existsSync(resolve(dir, '.git'))) {
    const up = dirname(dir);
    if (up === dir) return resolve(from);
    dir = up;
  }
  return dir;
}

const GIT_TIMEOUT_MS = 2000;

function headCommit(root: string): string | undefined {
  const done = spawnSync('git', ['rev-parse', '--short=12', 'HEAD'], {
    cwd: root,
    encoding: 'utf8',
    timeout: GIT_TIMEOUT_MS,
  });
  return done.status === 0 ? done.stdout.trim() : undefined;
}

/** `clean` for an unchanged tree, else `dirty:<hash>` of `git status` and the per-file diff sizes; undefined when git fails. */
export function treeMark(root: string): string | undefined {
  const git = (args: string[]) =>
    spawnSync('git', args, { cwd: root, encoding: 'utf8', timeout: GIT_TIMEOUT_MS, maxBuffer: 16 * 1024 * 1024 });
  const status = git(['status', '--porcelain']);
  if (status.status !== 0) return undefined;
  if (status.stdout.trim() === '') return 'clean';
  const diff = git(['diff', 'HEAD', '--numstat']);
  const hash = createHash('sha1')
    .update(status.stdout)
    .update(diff.status === 0 ? diff.stdout : '')
    .digest('hex');
  return `dirty:${hash.slice(0, 12)}`;
}

/** What the reporter writes through (an EventWriter in production; a test gives a fake). */
export interface RecordSink {
  write(record: object): void;
  /** Replaces the progress file (optional: a fake need not). */
  putProgress?(file: string, progress: object): void;
}

/** Observe-only inputs a test can replace. */
export interface ReporterDeps {
  env?: Record<string, string | undefined>;
  sink?: RecordSink;
  commit?: (root: string) => string | undefined;
  tree?: (root: string) => string | undefined;
  warn?: (text: string) => void;
}

/**
 * Appends one record per finished test to tests.jsonl (see record.ts). Every record hook is contained: the first failure logs one warning and disables
 * the records for the rest of the run, so none of them can throw into Vitest. The one result it changes: a run that skipped every test of a device
 * file fails (empty-run.ts). The DSP use and the declared device and mode arrive in the test's
 * `meta` (dsp-usage.ts).
 */
export default class TestEventsReporter implements Reporter {
  #sink: RecordSink | undefined;
  #ctx: RunContext | undefined;
  #root = '';
  #off = false;
  /** Whether this run may skip every test on purpose: a `-t` name filter, or the setup-only read audit. */
  #mayBeEmpty: boolean;
  #progress: ProgressTracker | undefined;
  #progressFile: string | undefined;
  #warn: (text: string) => void;

  constructor(deps: ReporterDeps = {}) {
    this.#warn = deps.warn ?? ((text) => console.warn(text));
    this.#mayBeEmpty = setupOnly(deps.env ?? process.env);
    this.#guard(() => {
      const env = deps.env ?? process.env;
      this.#root = worktreeRoot(process.cwd());
      const file = eventsFile(env, this.#root, process.pid);
      this.#sink = deps.sink ?? new EventWriter(file);
      if (!deps.sink) pruneIfDue(join(this.#root, 'out'), Date.now(), undefined, [file, `${file}.1`]);
      let commit: string | undefined;
      try {
        commit = (deps.commit ?? headCommit)(this.#root);
      } catch {
        commit = undefined;
      }
      let tree: string | undefined;
      try {
        tree = (deps.tree ?? treeMark)(this.#root);
      } catch {
        tree = undefined;
      }
      this.#ctx = {
        run: env.DIGI_RUN_DIR ? basename(env.DIGI_RUN_DIR) : `${process.pid}-${Date.now()}`,
        lane: basename(this.#root),
        commit,
        tree,
        task: taskOfEnv(env),
      };
      this.#progress = new ProgressTracker(this.#ctx.run, this.#ctx.task);
      this.#progressFile = progressFile(env, process.pid);
    });
  }

  /** Runs one hook body; a failure warns once and turns the reporter off. */
  #guard(body: () => void): void {
    if (this.#off) return;
    try {
      body();
    } catch (error) {
      this.#off = true;
      this.#warn(`test-events reporter disabled: ${caughtText(error)}`);
    }
  }

  #emit(make: (ctx: RunContext) => object | undefined): void {
    this.#guard(() => {
      const record = this.#sink && this.#ctx ? make(this.#ctx) : undefined;
      if (record) this.#sink?.write(record);
    });
  }

  #putProgress(): void {
    if (this.#progressFile && this.#progress)
      this.#sink?.putProgress?.(this.#progressFile, this.#progress.snapshot(Date.now()));
  }

  #file(testCase: TestCase | TestModule): string {
    const id = testCase.type === 'module' ? testCase.moduleId : testCase.module.moduleId;
    return relative(this.#root, id);
  }

  onTestModuleCollected(module: TestModule): void {
    this.#emit((ctx) => {
      const file = this.#file(module);
      const total = [...module.children.allTests()].length;
      this.#progress?.plan(file, total);
      this.#putProgress();
      return planRecord(ctx, file, total, Date.now());
    });
  }

  onTestCaseReady(testCase: TestCase): void {
    this.#emit((ctx) => {
      const now = Date.now();
      this.#progress?.start(this.#file(testCase), testCase.fullName, now);
      this.#putProgress();
      return startRecord(ctx, this.#file(testCase), testCase.fullName, now);
    });
  }

  onInit(vitest: { config: { testNamePattern?: RegExp } }): void {
    this.#mayBeEmpty ||= vitest.config.testNamePattern !== undefined;
  }

  /** Apart from the records' guard: a failed record write must not switch the rule off. */
  #failEmptyRuns(modules: readonly TestModule[]): void {
    if (this.#mayBeEmpty) return;
    try {
      for (const failure of emptyRuns(modules)) {
        console.error(failure);
        process.exitCode = 1;
      }
    } catch (error) {
      this.#guard(() => {
        throw error;
      });
    }
  }

  onTestRunEnd(modules: readonly TestModule[]): void {
    this.#failEmptyRuns(modules);
    for (const module of modules) {
      this.#emit((ctx) => {
        const usage = (module.meta() as Record<string, unknown>)[META_FILE_DSP] as DspUsage | undefined;
        return usage?.used ? unattributedRecord(ctx, this.#file(module), usage, Date.now()) : undefined;
      });
      // A hook or a collection error: Vitest marks the tests skipped, so the text is only here.
      this.#guard(() => {
        const failing: [string, readonly { message?: string }[]][] = [
          ['', module.errors()],
          ...[...module.children.allSuites()].map((suite): [string, readonly { message?: string }[]] => [
            suite.fullName,
            suite.errors(),
          ]),
        ];
        for (const [name, errors] of failing) {
          const text = errorText(errors);
          if (text) this.#emit((ctx) => suiteErrorRecord(ctx, this.#file(module), name, text, Date.now()));
        }
      });
    }
  }

  onTestCaseResult(testCase: TestCase): void {
    this.#emit((ctx) => {
      const diagnostic = testCase.diagnostic();
      const result = testCase.result();
      this.#progress?.finish(this.#file(testCase), testCase.fullName, Date.now());
      this.#putProgress();
      return buildRecord(ctx, {
        file: this.#file(testCase),
        name: testCase.fullName,
        start: diagnostic?.startTime ?? Date.now(),
        durationMs: diagnostic?.duration ?? 0,
        state: result.state,
        errors: result.state === 'failed' ? result.errors : undefined,
        meta: { ...(testCase.module.meta() as object), ...(testCase.meta() as object) },
      });
    });
  }
}
