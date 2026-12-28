// A gate command as data, and the one place that renders it to the arguments of `nx`.
//   { verb: 'affected' | 'run-many', diff: [...], targets: [...], flags: [...], projects?: [...] }
// `diff` is what selects projects for `affected`; `flags` are the other flags; `projects` names a shard's projects for `run-many`.
// A command without `targets` is a raw one (the arguments given without a level): `flags` alone.

/**
 * The refusal of the arguments a gate call would not honour, or undefined. Without a level or tier the arguments go to `nx affected`,
 * which takes no verb of its own and ignores a project list; a level or tier other than a `runMany` one selects by the diff, so it
 * ignores one too (and the device selection does not read it). `tiered` tells whether `--tier`/`--level` was given.
 */
export function refusalOf(args, { tiered = false, runMany = false } = {}) {
  const verb = !tiered && args[0] && !args[0].startsWith('-') ? args[0] : undefined;
  const projects = runMany ? undefined : args.find((arg) => /^(-p|--projects)(=|$)/.test(arg));
  if (!verb && !projects) return undefined;
  const rest = verb ? args.slice(1) : args;
  return [
    `gate: ${verb ? `'${verb}'` : `'${projects}'`} is not honoured here: the gate selects by the diff, so the call would run other tasks than the ones named.`,
    `To run named tasks: node tools/nx/nx.mjs ${verb ?? 'run-many'} ${rest.join(' ')}`,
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
