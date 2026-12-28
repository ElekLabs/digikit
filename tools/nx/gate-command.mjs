// A gate command as data, and the one place that renders it to the arguments of `nx`.
//   { verb: 'affected' | 'run-many', diff: [...], targets: [...], flags: [...], projects?: [...] }
// `diff` is what selects projects for `affected`; `flags` are the other flags; `projects` names a shard's projects for `run-many`.
// A command without `targets` is a raw one (the arguments given without a level): `flags` alone.

const isExplainFlag = (arg) => arg === '--explain' || arg.startsWith('--explain=');

/** Whether the arguments ask for the plan only (`--explain`, or `--explain=FILE`). */
export const asksExplain = (args) => args.some(isExplainFlag);

/** The commands of a plan-only run: every one carries the flag, because a command without it runs its tasks. */
export const explainOnly = (commands) =>
  commands.map((c) => (asksExplain(c.flags) ? c : { ...c, flags: [...c.flags, '--explain'] }));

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
