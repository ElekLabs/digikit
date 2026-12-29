// What the read-only filter (readonly-bash.mjs) allows. Everything else is refused.
import { spawnSync } from 'node:child_process';
import { get, isObject, parseHookInput } from './hook-input.mjs';
import { realPath } from './posix-path.mjs';
import { DIGIT, isBlank, printable } from './python-text.mjs';
import { splitCommand } from './shell-words.mjs';

const ALLOWED_SUBCOMMANDS = new Set(
  'blame diff diff-files diff-index diff-tree grep log ls-files ls-tree merge-base rev-parse show status'.split(' '),
);
const ALLOWED_GLOBAL_FLAGS = new Set(['--literal-pathspecs', '--no-optional-locks', '--no-pager']);

const FW_PREFIX = ['uv', 'run', 'python', '-m', 'tools.coldfire.fw'];
const FW_SUBCOMMANDS = new Set(
  'atlas callees callers catalog class decomp disasm dossier fn path port search sql stores str xref'.split(' '),
);
const NX_SHOW_PREFIX = ['pnpm', 'nx:pilot', 'show'];
const NX_SHOW_SUBCOMMANDS = new Set(['project', 'projects', 'target']);
const NX_SHOW_FLAGS = new Set(['--json', '--verbose', '--affected']);
const NX_SHOW_VALUE_FLAGS = new Set(['--check', '--base', '--head']);
const PROFILES = new Set(['reviewer', 'architect']);
const CONTEXT_FLAG = new RegExp(`^-[ABCm]${DIGIT}+$`, 'u');

// Long options that run programs or write files. git accepts any unambiguous prefix of a long option, so a word that
// abbreviates one of these is refused too.
const FORBIDDEN_LONG = [
  '--ext-diff',
  '--textconv',
  '--no-index',
  '--output',
  '--paginate',
  '--open-files-in-pager',
  '--exec-path',
];
const FORBIDDEN_ARGUMENTS = new Set(['--ext-diff', '--no-index', '--paginate', '--textconv', '-p']);

// git grep is checked against a positive allowlist: short flags (also clustered), flags with a value, long flags.
const GREP_SHORT = new Set('nilwLcEFPhHvIoz');
const GREP_VALUE_SHORT = new Set(['-e', '-f', '-A', '-B', '-C', '-m']);
const GREP_LONG = new Set(
  (
    '--line-number --ignore-case --word-regexp --files-with-matches --name-only --files-without-match --count ' +
    '--extended-regexp --basic-regexp --fixed-strings --perl-regexp --invert-match --no-color --heading --break ' +
    '--full-name --null --column --only-matching --cached --untracked --and --or --not --all-match --text --max-depth ' +
    '--context --after-context --before-context --max-count --function-context --show-function'
  ).split(' '),
);

class Refusal extends Error {}
const deny = (reason) => {
  throw new Refusal(reason);
};

const optionName = (word) => word.split('=', 1)[0];
const startsWith = (words, prefix) => prefix.every((word, i) => words[i] === word);

function abbreviatesForbidden(word) {
  if (!word.startsWith('--') || [...word].length < 4) return false;
  return FORBIDDEN_LONG.some((option) => option.startsWith(optionName(word)));
}

/** The first character the shell would expand: `$` or a backquote outside single quotes; a glob, brace, tilde, parenthesis or
 *  `!` outside any quotes. The word checks run on split words, so text the shell rewrites must not pass. */
export function unquotedExpansion(command) {
  let single = false;
  let double = false;
  let escaped = false;
  for (const c of command) {
    if (escaped) escaped = false;
    else if (c === '\\' && !single) escaped = true;
    else if (c === "'" && !double) single = !single;
    else if (c === '"' && !single) double = !double;
    else if ('$`'.includes(c) && !single) return c;
    // globs, braces, tilde; zsh `=(...)` process substitution and `!` history expansion
    else if ('{}*?[]~()!'.includes(c) && !single && !double) return c;
  }
  return null;
}

function checkGrep(args) {
  for (let i = 0; i < args.length; i++) {
    const word = args[i];
    if (word === '--') return;
    if (!word.startsWith('-') || word === '-') continue;
    if (GREP_VALUE_SHORT.has(word)) i += 1;
    else if (CONTEXT_FLAG.test(word)) continue;
    else if (word.startsWith('--')) {
      if (!GREP_LONG.has(optionName(word))) deny(`git grep option ${word} is not on the allowlist`);
    } else if (
      !word
        .slice(1)
        .split('')
        .every((flag) => GREP_SHORT.has(flag))
    ) {
      deny(`git grep option ${word} is not on the allowlist`);
    }
  }
}

function checkFw(words) {
  if (!FW_SUBCOMMANDS.has(words[FW_PREFIX.length])) deny('fw.py subcommand is not on the architect allowlist');
}

function checkNxShow(words) {
  const rest = words.slice(NX_SHOW_PREFIX.length);
  if (!NX_SHOW_SUBCOMMANDS.has(rest[0])) deny('only `pnpm nx:pilot show target|project|projects` is allowed');
  for (let i = 1; i < rest.length; i++) {
    const word = rest[i];
    if (NX_SHOW_VALUE_FLAGS.has(optionName(word))) {
      if (!word.includes('=')) i += 1;
    } else if (word.startsWith('-') && !NX_SHOW_FLAGS.has(word)) {
      // e.g. --web starts a local server
      deny(`nx show option ${word} is not on the allowlist`);
    }
  }
}

/** The worktrees of this repository (the hook runs in the project directory). Throws when git cannot answer in time. */
function worktreeRoots() {
  const git = spawnSync('git', ['worktree', 'list', '--porcelain'], { timeout: 2000, killSignal: 'SIGKILL' });
  if (git.error) throw git.error;
  return (
    new TextDecoder('utf-8', { fatal: true })
      .decode(git.stdout)
      // str.splitlines
      // oxlint-disable-next-line eslint/no-control-regex
      .split(/\r\n|[\n\r\v\f\x1c-\x1e\x85\u2028\u2029]/)
      .filter((line) => line.startsWith('worktree '))
      .map((line) => realPath(line.slice('worktree '.length)))
  );
}

function insideWorktree(directory) {
  const path = realPath(directory);
  return worktreeRoots().some((root) => path === root || path.startsWith(`${root}/`));
}

/** Refuses `command` unless the profile allows it. */
export function checkCommand(command, profile) {
  if (/[\n;&|<>`]/.test(command) || command.includes('$(')) {
    deny('shell operators, substitutions, and redirections are not allowed');
  }
  const expanded = unquotedExpansion(command);
  if (expanded !== null) deny(`unquoted '${expanded}': shell expansion is not allowed (quote patterns)`);
  let words;
  try {
    words = splitCommand(command);
  } catch {
    deny('command could not be parsed');
  }

  if (profile === 'architect' && startsWith(words, FW_PREFIX)) return checkFw(words);
  if (startsWith(words, NX_SHOW_PREFIX)) return checkNxShow(words);
  if (words[0] !== 'git') deny('only read-only Git commands are allowed');

  let index = 1;
  let sawDirectory = false;
  while (index < words.length) {
    const word = words[index];
    if (ALLOWED_GLOBAL_FLAGS.has(word)) {
      index += 1;
    } else if (word === '-C' && !sawDirectory) {
      if (index + 1 >= words.length) deny('git -C requires a directory');
      // a foreign repository's config (fsmonitor, textconv, diff.external) could run a program
      if (!insideWorktree(words[index + 1])) deny('git -C must name a worktree of this repository');
      sawDirectory = true;
      index += 2;
    } else break;
  }

  if (!ALLOWED_SUBCOMMANDS.has(words[index])) deny(`Git subcommand is not on the ${profile} allowlist`);
  if (words[index] === 'grep') checkGrep(words.slice(index + 1));

  for (const word of words.slice(index + 1)) {
    if (abbreviatesForbidden(word)) deny(`${word} is (an abbreviation of) a forbidden option`);
    if (FORBIDDEN_ARGUMENTS.has(word)) deny(`${word} is not allowed`);
    if (word === '-c' || word.startsWith('-c=')) deny('Git configuration overrides are not allowed');
    if (word.startsWith('--config-env') || word.startsWith('--exec-path')) {
      deny('Git execution/configuration overrides are not allowed');
    }
    if (word.startsWith('--open-files-in-pager') || (word.startsWith('-O') && [...word].length > 2)) {
      deny('commands may not run a program on the matches');
    }
    if (word.startsWith('--output')) deny('commands may not write output files');
  }
}

/** The hook's answer to its arguments and the bytes of one event: exit status, stdout and stderr. `readInput` is not called
 *  for bad arguments. Whatever fails is a refusal. */
export async function answer(args, readInput) {
  let profile = 'reviewer';
  try {
    if (args.length === 2 && args[0] === '--profile' && PROFILES.has(args[1])) profile = args[1];
    else if (args.length) deny('hook was configured with an unknown profile');
    const input = await readInput();
    let payload;
    try {
      payload = parseHookInput(input);
    } catch {
      deny('hook input was not valid JSON');
    }
    const toolInput = isObject(payload) ? get(payload, 'tool_input') : null;
    const command = isObject(toolInput) ? get(toolInput, 'command') : null;
    if (typeof command !== 'string' || isBlank(command)) deny('missing command');
    checkCommand(command, profile);
    return { code: 0, stdout: '{}\n', stderr: '' };
  } catch (error) {
    const reason = error instanceof Refusal ? error.message : `the filter failed: ${error.message}`;
    return { code: 2, stdout: '', stderr: printable(`Blocked ${profile} Bash command: ${reason}\n`) };
  }
}
