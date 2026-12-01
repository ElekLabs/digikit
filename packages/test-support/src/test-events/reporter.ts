import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { basename, dirname, relative, resolve } from 'node:path';
import type { Reporter, TestCase, TestModule } from 'vitest/node';
import { META_FILE_DSP, type DspUsage } from './dsp-usage.ts';
import { buildRecord, planRecord, startRecord, taskOfEnv, unattributedRecord, type RunContext } from './record.ts';
import { EventWriter, eventsFile } from './writer.ts';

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

function headCommit(root: string): string | undefined {
  const done = spawnSync('git', ['rev-parse', '--short=12', 'HEAD'], { cwd: root, encoding: 'utf8' });
  return done.status === 0 ? done.stdout.trim() : undefined;
}

/**
 * Observe-only: appends one record per finished test to tests.jsonl (see record.ts). It asserts nothing and changes no
 * result; a write error is dropped. The DSP use and the declared device and mode arrive in the test's `meta`
 * (dsp-usage.ts).
 */
export default class TestEventsReporter implements Reporter {
  #writer: EventWriter;
  #ctx: RunContext;
  #root: string;

  constructor() {
    const env = process.env;
    this.#root = worktreeRoot(process.cwd());
    this.#writer = new EventWriter(eventsFile(env, this.#root, process.pid));
    this.#ctx = {
      run: env.DIGI_RUN_DIR ? basename(env.DIGI_RUN_DIR) : `${process.pid}-${Date.now()}`,
      lane: basename(this.#root),
      commit: headCommit(this.#root),
      task: taskOfEnv(env),
    };
  }

  onTestRunEnd(modules: readonly TestModule[]): void {
    for (const module of modules) {
      const usage = (module.meta() as Record<string, unknown>)[META_FILE_DSP] as DspUsage | undefined;
      if (usage?.used) this.#writer.write(unattributedRecord(this.#ctx, this.#file(module), usage, Date.now()));
    }
  }

  #file(testCase: TestCase | TestModule): string {
    const id = testCase.type === 'module' ? testCase.moduleId : testCase.module.moduleId;
    return relative(this.#root, id);
  }

  onTestModuleCollected(module: TestModule): void {
    this.#writer.write(planRecord(this.#ctx, this.#file(module), [...module.children.allTests()].length, Date.now()));
  }

  onTestCaseReady(testCase: TestCase): void {
    this.#writer.write(startRecord(this.#ctx, this.#file(testCase), testCase.fullName, Date.now()));
  }

  onTestCaseResult(testCase: TestCase): void {
    const diagnostic = testCase.diagnostic();
    const result = testCase.result();
    this.#writer.write(
      buildRecord(this.#ctx, {
        file: this.#file(testCase),
        name: testCase.fullName,
        start: diagnostic?.startTime ?? Date.now(),
        durationMs: diagnostic?.duration ?? 0,
        state: result.state,
        meta: { ...(testCase.module.meta() as object), ...(testCase.meta() as object) },
      }),
    );
  }
}
