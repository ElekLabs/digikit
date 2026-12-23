// A gate command as data, and the one place that renders it to the arguments of `nx`.
//   { verb: 'affected' | 'run-many', diff: [...], targets: [...], flags: [...], projects?: [...] }
// `diff` is what selects projects for `affected`; `flags` are the other flags; `projects` names a shard's projects for `run-many`.
// A command without `targets` is a raw one (the arguments given without a level): `flags` alone.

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
  return { verb: 'run-many', targets: command.targets, flags: command.flags, projects };
}
