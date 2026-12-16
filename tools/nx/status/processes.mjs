// The process table: `ps -Ao pid,ppid,pcpu,rss,etime,command` (macOS and Linux) parsed into records, plus the
// questions the status report asks of it. Pure functions over the parsed rows.

// "[[dd-]hh:]mm:ss" in seconds.
export const etimeSeconds = (text) => {
  const m = /^(?:(\d+)-)?(?:(\d+):)?(\d+):(\d+)$/.exec(text.trim());
  if (!m) return 0;
  const [, d = 0, h = 0, min, s] = m;
  return ((Number(d) * 24 + Number(h)) * 60 + Number(min)) * 60 + Number(s);
};

export const parsePs = (text) =>
  text
    .split('\n')
    .map((line) => /^\s*(\d+)\s+(\d+)\s+([\d.]+)\s+(\d+)\s+(\S+)\s+(.*)$/.exec(line))
    .filter(Boolean)
    .map((m) => ({
      pid: Number(m[1]),
      ppid: Number(m[2]),
      cpu: Number(m[3]),
      rssKb: Number(m[4]),
      ageS: etimeSeconds(m[5]),
      command: m[6],
    }));

// `pid` and everything below it.
export const subtree = (procs, pid) => {
  const kids = new Map();
  for (const p of procs) kids.set(p.ppid, [...(kids.get(p.ppid) ?? []), p]);
  const out = [];
  const walk = (id) => {
    const self = procs.find((p) => p.pid === id);
    if (self) out.push(self);
    for (const kid of kids.get(id) ?? []) if (kid.pid !== id) walk(kid.pid);
  };
  walk(pid);
  return out;
};

export const EMULATOR = /(^|\/)digi-emud(-nodsp)?(\s|$)/;
export const isEmulator = (p) => EMULATOR.test(p.command.split(/\s--/)[0]);

// The worktree whose root path appears in the command (the longest root wins), else undefined.
export const laneOf = (command, worktrees) =>
  [...worktrees]
    .toSorted((a, b) => b.length - a.length)
    .find((root) => command.includes(`${root}/`) || command.endsWith(root) || command.includes(`${root} `));

// A short form of a command for one table cell: the script or program after the interpreter, without the lane path.
export const summarize = (command, worktrees = [], max = 60) => {
  let text = command;
  for (const root of worktrees) text = text.split(`${root}/`).join('');
  text = text.replace(/^\S*\/(node|python3?|uv)\s+(--\S+\s+\S+\s+)*/, '').replace(/\s+/g, ' ');
  return text.length > max ? `${text.slice(0, max - 1)}…` : text;
};

// The worktree that contains `path` (the longest root wins), else undefined.
export const laneOfPath = (path, worktrees) =>
  path === undefined
    ? undefined
    : [...worktrees]
        .toSorted((a, b) => b.length - a.length)
        .find((root) => path === root || path.startsWith(`${root}/`));

// `lsof -a -d cwd -p PIDS -Fn` output as { pid: cwd }.
export const parseLsofCwd = (text) => {
  const out = {};
  let pid;
  for (const line of text.split('\n')) {
    if (line.startsWith('p')) pid = Number(line.slice(1));
    else if (line.startsWith('n') && pid !== undefined) out[pid] = line.slice(1);
  }
  return out;
};

// Processes whose working directory names their worktree: launcher roots (a shell whose command only carries the
// launcher text) and `claude` sessions.
export const LAUNCHER_TEXT = /tools\/nx\/(nx|gate)\.mjs/;
const CLAUDE_SUBCOMMAND = /^(daemon|bg-pty-host|bg-spare|mcp|doctor|update|install)$|--chrome-native-host|--bg-/;
export const isClaudeSession = (p) => {
  const [argv0, second = ''] = p.command.split(/\s+/);
  return /(^|\/)claude$/.test(argv0) && !CLAUDE_SUBCOMMAND.test(second) && !/--chrome-native-host/.test(p.command);
};
export const wantsCwd = (p) => LAUNCHER_TEXT.test(p.command) || isClaudeSession(p);

// What a process below a slot holder is, for the CPU breakdown: the emulator, the coupled runner, a build, anything else.
export const processKind = (p) => {
  const head = p.command.split(/\s--/)[0];
  if (EMULATOR.test(head)) return 'digi-emud';
  if (/coupled-run|tools\.emulator\.coupled/.test(head)) return 'coupled-run';
  if (/(^|\/)(cargo|rustc)(\s|$)/.test(head.split(/\s/)[0])) return 'cargo';
  return 'other';
};

// `ps eww -Ao pid,tty,command` (the command line followed by the process environment) as { pid: { tty, task } }: the
// terminal, and the Nx task ("project:target") whose environment the process inherited. Every process below an Nx task
// carries NX_TASK_TARGET_PROJECT and NX_TASK_TARGET_TARGET, so no ancestry walk is needed for the task.
export const parsePsEnv = (text) => {
  const out = {};
  for (const line of text.split('\n')) {
    const m = /^\s*(\d+)\s+(\S+)\s+(.*)$/.exec(line);
    if (!m) continue;
    const project = /(?:^|\s)NX_TASK_TARGET_PROJECT=(\S+)/.exec(m[3])?.[1];
    const target = /(?:^|\s)NX_TASK_TARGET_TARGET=(\S+)/.exec(m[3])?.[1];
    out[Number(m[1])] = {
      tty: m[2] === '??' || m[2] === '?' ? undefined : m[2],
      task: project && target ? `${project}:${target}` : undefined,
    };
  }
  return out;
};

// A short name for a lane process: the program, and for an interpreter or launcher the script or subcommand after it.
const LAUNCHERS = /^(node|python3?|uv|pnpm|npm|sh|bash|zsh|sccache)$/;
export const commandName = (command) => {
  const [argv0 = '', ...rest] = command.trim().split(/\s+/);
  const base = argv0.split('/').pop();
  if (!LAUNCHERS.test(base)) return base;
  const next = rest.find((a) => !a.startsWith('-') && !/^(run|exec|python3?)$/.test(a));
  return next ? `${base} ${next.split('/').pop()}` : base;
};

// Where a process outside every lane comes from: the operating system, or a program the user runs.
const SYSTEM_PATH = /^\/(System|usr\/(libexec|sbin)|sbin|Library\/(Apple|Frameworks))\//;
export const outsideScope = (command) => (SYSTEM_PATH.test(command) ? 'system' : 'user app');
