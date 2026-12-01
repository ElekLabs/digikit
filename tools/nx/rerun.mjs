// The command that reruns only the failing tests of a failed task, printed under its failure block (failures.mjs).
// The failing tests come from the task's output: nextest `FAIL [..] binary test`, Vitest ` FAIL  file > test` and
// pytest `FAILED path::test`. A target that forwards extra arguments (nx:run-commands, the default) reruns through
// `pnpm nx:pilot run P:T -- ...`; one with `forwardAllArgs: false` (the Vitest targets) gets its own command with the
// filter appended, because Nx would drop the arguments.
import { existsSync, readFileSync } from 'node:fs';
import { stripAnsi } from './failures.mjs';

const MAX_NAMES = 8;
const NEXTEST =
  /^\s*(?:FAIL|SIGABRT|SIGSEGV|TIMEOUT|LEAK-FAIL)\s+\[[^\]]*\]\s+(?:\(\s*\d+\/\s*\d+\)\s+)?\S+\s+(\S.*?)\s*$/;
const VITEST = /^\s*FAIL\s+(?:\S+\s+)?(\S+\.(?:[cm]?[jt]sx?))\s+>\s+(.+?)\s*$/;
const PYTEST = /^FAILED\s+(\S+::\S+?)(?:\s+-\s.*)?$/;

const unique = (list) => [...new Set(list)];
export const shellQuote = (s) => (/^[\w@%+=:,./-]+$/.test(s) ? s : `'${s.replace(/'/g, `'\\''`)}'`);
const escapeRegex = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

// The failing tests of an output: { kind: 'nextest' | 'vitest' | 'pytest', names, files? } or undefined.
export function failedTests(output) {
  const lines = stripAnsi(output).split('\n');
  const nextest = unique(lines.map((l) => NEXTEST.exec(l)?.[1]).filter(Boolean));
  if (nextest.length) return { kind: 'nextest', names: nextest };
  const vitest = lines.map((l) => VITEST.exec(l)).filter(Boolean);
  if (vitest.length) {
    // "file > suite > test": the test name is what follows the file, inner suites included.
    return {
      kind: 'vitest',
      names: unique(vitest.map((m) => m[2])),
      files: unique(vitest.map((m) => m[1])),
    };
  }
  const pytest = unique(lines.map((l) => PYTEST.exec(l)?.[1]).filter(Boolean));
  if (pytest.length) return { kind: 'pytest', names: pytest };
  return undefined;
}

// `target`: { command, forwardAllArgs } of the Nx target (command may be undefined for other executors).
export function rerunHint(id, output, target = {}) {
  const failed = failedTests(output);
  if (!failed) return undefined;
  const names = failed.names.slice(0, MAX_NAMES);
  const more = failed.names.length > names.length ? ` (first ${names.length} of ${failed.names.length})` : '';
  const forwards = target.forwardAllArgs !== false;
  let filter;
  if (failed.kind === 'vitest') {
    // -t is a regex over the full name; the last segment of "a > b > c" is the test.
    const pattern = names.map((n) => escapeRegex(n.split(' > ').pop())).join('|');
    filter = [...failed.files, '-t', pattern];
  } else if (failed.kind === 'nextest') {
    // Positional name filters are substring matches and combine with the target's own -E.
    filter = names.map((n) => n.split(/\s+/).pop());
  } else filter = names;
  const quoted = filter.map(shellQuote).join(' ');
  if (forwards && target.command !== undefined)
    return `rerun only these${more}: pnpm nx:pilot run ${id} --skip-nx-cache -- ${quoted}`;
  if (!target.command || target.exact === false) return undefined;
  // Nx ran the command in the target's cwd and with its env: the printed command must do the same, or it is not printed.
  const cd = target.cwd && target.cwd !== '.' ? `cd ${shellQuote(target.cwd)} && ` : '';
  const env = Object.entries(target.env ?? {})
    .map(([name, value]) => `${name}=${shellQuote(String(value))} `)
    .join('');
  return `rerun only these${more}: ${cd}${env}${target.command} ${quoted}`;
}

// The target of `id` ("project:target") in the Nx project graph file, or {}.
export function targetOf(id, file = '.nx/workspace-data/project-graph.json') {
  if (!existsSync(file)) return {};
  const at = id.lastIndexOf(':');
  try {
    const node = JSON.parse(readFileSync(file, 'utf8')).nodes[id.slice(0, at)];
    const target = node?.data?.targets?.[id.slice(at + 1)];
    const options = target?.options ?? {};
    const { command, forwardAllArgs } = options;
    const root = node?.data?.root ?? '.';
    const fill = (text) => text.replaceAll('{workspaceRoot}', '.').replaceAll('{projectRoot}', root);
    const cwd = typeof options.cwd === 'string' ? fill(options.cwd) : undefined;
    const env = options.env && typeof options.env === 'object' ? options.env : undefined;
    // Anything the hint cannot reproduce (an env file, extra args, a placeholder left over) leaves the command unprintable.
    const exact =
      !options.envFile &&
      !options.args &&
      ![command, cwd, ...Object.values(env ?? {})].some((v) => typeof v === 'string' && /\{\w+\}/.test(v));
    return { command: typeof command === 'string' ? command : undefined, forwardAllArgs, cwd, env, exact };
  } catch {
    return {};
  }
}

export const hintFor = (id, output) => rerunHint(id, output, targetOf(id));
