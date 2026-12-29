// A gate command as data, and the one place that renders it to the arguments of `nx`.
//   { verb: 'affected' | 'run-many', diff: [...], targets: [...], flags: [...], projects?: [...] }
// `diff` is what selects projects for `affected`; `flags` are the other flags; `projects` names a shard's projects for `run-many`.
// A command without `targets` is a raw one (the arguments given without a level): `flags` alone.

import { parseArgs } from 'node:util';

const isExplainFlag = (arg) => arg === '--explain' || arg.startsWith('--explain=');

/** Whether the arguments ask for the plan only (`--explain`, or `--explain=FILE`). */
export const asksExplain = (args) => args.some(isExplainFlag);

/** The commands of a plan-only run: every one carries the flag, because a command without it runs its tasks. */
export const explainOnly = (commands) =>
  commands.map((c) => (asksExplain(c.flags) ? c : { ...c, flags: [...c.flags, '--explain'] }));

// The `nx affected` flags that take a value: without them the value would read as a verb or a task.
const VALUE_FLAGS = [
  'base',
  'head',
  'files',
  'uncommitted',
  'untracked',
  'exclude',
  'parallel',
  'configuration',
  'graph',
];
const OPTIONS = Object.fromEntries([
  ...[...VALUE_FLAGS, 'target', 'output-style', 'nxBail'].map((name) => [name, { type: 'string' }]),
  ['targets', { type: 'string', short: 't' }],
  ['projects', { type: 'string', short: 'p' }],
  ['c', { type: 'string', short: 'c' }],
]);
const VERBS = new Set(['affected', 'run', 'run-many']);

/**
 * The refusal of the arguments a gate call would not honour, or undefined. Without a level or tier the arguments go to `nx affected`,
 * which takes no verb of its own and ignores a project list; a level or tier other than a `runMany` one selects by the diff, so it
 * ignores one too (and the device selection does not read it).
 */
export function refusalOf(args, { runMany = false } = {}) {
  const { tokens } = parseArgs({ args, options: OPTIONS, strict: false, allowPositionals: true, tokens: true });
  const verb = tokens.find((t) => t.kind === 'positional' && (VERBS.has(t.value) || t.value.includes(':')));
  const projects = runMany ? undefined : tokens.find((t) => t.kind === 'option' && t.name === 'projects');
  if (!verb && !projects) return undefined;
  const rest = args.filter((_, i) => i !== verb?.index);
  const command = verb?.value.includes(':') ? `run ${verb.value}` : (verb?.value ?? 'run-many');
  return [
    `gate: '${verb?.value ?? projects.rawName}' is not honoured here: the gate selects its tasks by the diff, so it would run other tasks than the ones named.`,
    `To run named tasks: node tools/nx/nx.mjs ${[command, ...rest].join(' ')}`,
  ].join('\n');
}

/** The `nx` arguments of a command. */
export function renderCommand({ verb, diff = [], targets, flags = [], projects }) {
  if (!targets) return [verb, ...flags];
  return [
    verb,
    ...(projects ? [] : diff),
    '-t',
    targets.join(','),
    ...flags,
    ...(projects ? ['--projects', projects.join(',')] : []),
  ];
}

/** The same tasks as a `run-many` of `projects` (`affected` selects by project, so they name exactly the shard's tasks); none: no command. */
export function shardCommand(command, projects) {
  if (!projects.length) return undefined;
  return { verb: 'run-many', targets: command.targets, flags: withoutDiff(command.flags), projects };
}

/** `flags` without `--base`, `--head` and `--files` and their values: a `run-many` of projects takes no diff. */
function withoutDiff(flags) {
  const out = [];
  for (let i = 0; i < flags.length; i++) {
    const arg = flags[i];
    if (/^--(base|head|files)=/.test(arg)) continue;
    if (arg === '--base' || arg === '--head') i++;
    else if (arg === '--files') while (flags[i + 1] && !flags[i + 1].startsWith('-')) i++;
    else out.push(arg);
  }
  return out;
}
