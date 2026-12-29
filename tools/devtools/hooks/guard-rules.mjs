// What the agent guard (agent-guard.mjs) decides: the commands it blocks, the ones only Em starts, and the rest, which run.
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { get, isObject, parseHookInput } from './hook-input.mjs';
import { ancestors, isDirectory, isFile, joinPath, parentPath, purePath } from './posix-path.mjs';
import { asciiDigits, DIGIT, END, printable, SPACE, strip, WORD } from './python-text.mjs';
import { baseName, commandWords, logRead } from './log-read.mjs';
import { punctuationWords } from './shell-words.mjs';

const S = `[${SPACE}]`;
const NS = `[^${SPACE}]`;
// `\b` before and after a word character
const B = `(?<!${WORD})`;
const E = `(?!${WORD})`;
const re = (source, flags = 'u') => new RegExp(source, flags);

const SLEEP = re(String.raw`(?<!-|${WORD})sleep${S}+(${DIGIT}+(?:\.${DIGIT}+)?)([smhd]?)(?!\.|${WORD})`, 'gu');
const SLEEP_UNIT = { '': 1, s: 1, m: 60, h: 3600, d: 86400 };
const SLEEP_LIMIT_S = 60;

const TAIL_FOLLOW = re(String.raw`${B}tail${E}[^|;&\n]*${S}(?:-[a-zA-Z]*[fF][a-zA-Z]*|--follow${NS}*)(?=${S}|$)`);
const TIER_FULL = re(String.raw`--tier[ =]full${E}`);
const FULL_TEST = re(`${B}test:full${E}`);
// A quoted text. Inside double quotes a backslash matches only in pairs (`\\x`), as the Python pattern did.
const QUOTED = /'[^']*'|"[^"\\]*(?:\\\\[^\n][^"\\]*)*"/gu;
const SEGMENT_SPLIT = re(String.raw`${S}*(?:&&|\|\||[;|\n])${S}*`);
const ALL_AFFECTED = re(`--all-affected${E}`);
// `run-many` and `affected` with a test-device target (`-t test-device`, `--targets=test-device--x--DEV`) select by the flag, not by the change.
const DEVICE_TARGET = re(String.raw`(?:-t|--targets?)[ =]${NS}*test-device`);
const PROJECTS_FLAG = re(String.raw`(?:^|${S})(?:-p|--projects?)(?:[ =]|${S})`);
const MERGE_GATE = re(String.raw`${B}test:all${E}|${B}gate\.mjs${E}[^|;&\n]*--level[ =]all${E}`);
// Nx started without tools/nx/nx.mjs (`pnpm nx:pilot`), which checks a big device run; `show` and `graph` only list.
const DIRECT_NX = re(
  String.raw`(?:^| )(?:(?:pnpm(?: exec)?|npx) nx|${NS}*node_modules\/\.bin\/nx) (?!(?:show|graph) )`,
);
// A marker file: while it exists a device run or audit has the machine (docs/TESTING.md "Device window").
const DEVICE_WINDOW = 'out/device-window';
const GUARD_OFF = re(`^${S}*DIGI_GUARD=off${S}`);
// Commands that start the gate or the test selection; `--wide` lifts their limit of `fanOutLimit` device test files (config/gate.json).
const RUNNER = re(String.raw`(?:^|\/)(?:gate|test-subset)\.mjs${END}|^test:(?:${WORD}|[:\-])+${END}`);
const SHELLS = new Set(['bash', 'sh', 'zsh']);
const SHELL_COMMAND_FLAG = re(`^-${WORD}*c$`);
const OPERATOR = /^[;&|()<>]+$/u;

// Options of pytest and of the test runners that take a separate value; the value is not a test path.
const VALUE_OPTS = new Set(
  (
    '-k -m -p -c -o -n -W --rootdir --basetemp --confcutdir --junitxml --junit-xml --deselect --ignore --ignore-glob ' +
    '--override-ini --durations --maxfail --timeout --out --root --jobs --pytest-arg --log-file --cov --cov-report -r'
  ).split(' '),
);

/** The words after the test runner in one command segment, or null when it runs no test runner. */
function runnerArgs(words) {
  for (const [i, word] of words.entries()) {
    const previous = i ? words[i - 1] : '';
    if (['pytest', 'py.test'].includes(baseName(word)) && (i === 0 || ['-m', 'run', 'exec'].includes(previous))) {
      return words.slice(i + 1);
    }
    if (word === 'tools.devtools.test_outcomes' && previous === '-m' && words[i + 1] === 'run')
      return words.slice(i + 2);
  }
  return null;
}

/** The marker file of a device window: `out/device-window` of the checkout of `cwd` or of the main checkout its worktree shares. */
function deviceWindow(cwd) {
  const roots = ancestors(cwd);
  const git = spawnSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], {
    cwd,
    timeout: 5000,
    killSignal: 'SIGKILL',
  });
  if (!git.error) {
    const common = strip(new TextDecoder('utf-8', { fatal: true }).decode(git.stdout));
    if (common) roots.push(parentPath(purePath(common)));
  }
  return roots.map((root) => joinPath(root, DEVICE_WINDOW)).find(isFile) ?? null;
}

/** Whether `line` starts Nx itself, past the launcher and its checks, with a test-device target. */
function directNxDeviceRun(line) {
  const found = DIRECT_NX.exec(line);
  return found !== null && line.slice(found.index + found[0].length).includes('test-device');
}

const INTEGER = re(String.raw`^${S}*([+\-]?)(${DIGIT}+(?:_${DIGIT}+)*)${S}*$`);
/** Python's int() of a JSON value; null where it raises ValueError or TypeError. */
function integer(value) {
  if (typeof value === 'boolean') return Number(value);
  if (typeof value === 'number') {
    if (!Number.isFinite(value)) throw new Error('cannot convert float infinity to integer');
    return Math.trunc(value);
  }
  const found = typeof value === 'string' ? INTEGER.exec(value) : null;
  return found ? Number(found[1] + asciiDigits(found[2].replaceAll('_', ''))) : null;
}

/** `fanOutLimit` of the checkout of `cwd`, the one number that the gate uses too; 25 when it cannot be read. */
function fanOutLimit(cwd) {
  for (const root of ancestors(cwd)) {
    let config;
    try {
      config = JSON.parse(
        new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(
          readFileSync(joinPath(root, 'config/gate.json')),
        ),
      );
    } catch {
      continue;
    }
    const limit = isObject(config) && Object.hasOwn(config, 'fanOutLimit') ? integer(config.fanOutLimit) : null;
    if (limit !== null) return limit;
  }
  return 25;
}

/** The words of each simple command in `command`, quotes resolved; a `bash -c` text gives its own commands. */
export function commands(command) {
  // the words before an open quote still count
  const { words } = punctuationWords(command.replaceAll('\\\n', ' ').replaceAll('\n', ' ; '));
  const found = [[]];
  for (const word of words) {
    if (OPERATOR.test(word)) found.push([]);
    else found.at(-1).push(word);
  }
  for (const simple of found.slice()) {
    for (let i = 0; i < simple.length - 2; i++) {
      if (SHELLS.has(baseName(simple[i])) && SHELL_COMMAND_FLAG.test(simple[i + 1])) {
        for (const inner of commands(simple[i + 2])) found.push(inner);
      }
    }
  }
  return found.filter((simple) => simple.length);
}

/** The comma-separated values of every option in `names`.
 *  @returns {string[]} */
function optionValues(words, names) {
  const values = [];
  for (const [i, word] of words.entries()) {
    const eq = word.indexOf('=');
    if (!names.includes(eq < 0 ? word : word.slice(0, eq))) continue;
    for (const value of (eq < 0 ? (words[i + 1] ?? '') : word.slice(eq + 1)).split(',')) {
      if (value) values.push(value);
    }
  }
  return values;
}

/** How many device test runs one Nx command names. A target without a test name counts once for each project of `-p`. */
function namedDeviceTargets(words) {
  const targets = optionValues(words, ['-t', '--target', '--targets']).filter((t) => t.includes('test-device'));
  const projects = optionValues(words, ['-p', '--project', '--projects']).length;
  const unnamed = targets.filter((t) => t.includes('*') || t === 'test-device').length;
  if (unnamed && !projects) return 1e6;
  return targets.length - unnamed + unnamed * projects;
}

/** Why only Em may start `command`: a device run past the fan-out limit, or one that skips the check of a big device run
 *  (tools/nx/device-ready.mjs). Null when it is neither. */
export function needsEm(command, cwd) {
  const guardOff = command.includes('DIGI_GUARD=off');
  for (const words of commands(command)) {
    if (['git', 'grep', 'rg', 'echo', 'gh'].includes(words[0]) || words.includes('--explain')) continue;
    if (words.some((w) => RUNNER.test(w)) && words.some((w) => w === '--wide' || w.startsWith('--wide='))) {
      return (
        'a device run past the fan-out limit (--wide). Without --wide the gate names the shared files that ' +
        'select so many tests: narrow those first (docs/TESTING.md)'
      );
    }
    const line = words.join(' ');
    if (words.some((w) => w.startsWith('DIGI_DEVICE_RUN_OK='))) {
      return 'a device run that skips the ready-branch check (DIGI_DEVICE_RUN_OK)';
    }
    if (directNxDeviceRun(line)) {
      return "a device run through Nx itself, past the launcher's ready-branch check: use pnpm nx:pilot";
    }
    // `check` blocks these; DIGI_GUARD=off would let them run
    if (guardOff && (TIER_FULL.test(line) || FULL_TEST.test(line) || ALL_AFFECTED.test(line))) {
      return 'every device test (test:full, --tier full or --all-affected)';
    }
    const count = namedDeviceTargets(words);
    if (count > fanOutLimit(cwd) && (guardOff || count < 1e6)) {
      return 'a run of more device test targets than the fan-out limit';
    }
  }
  return null;
}

/** Python's `{value:g}` for a positive number: six digits, ties to even, no trailing zeros. */
export function general(value) {
  if (!Number.isFinite(value)) return 'inf';
  // 100 digits hold the exact value of a double of this size, so a tie is visible
  // oxlint-disable-next-line oxc/number-arg-out-of-range -- ES2018 allows 0 to 100
  const [mantissa, power] = value.toExponential(99).split('e');
  const digits = mantissa.replace('.', '');
  let kept = BigInt(digits.slice(0, 6));
  const rest = digits.slice(6);
  const half = '5'.padEnd(rest.length, '0');
  if (rest > half || (rest === half && kept % 2n === 1n)) kept += 1n;
  let exponent = Number(power);
  let text = String(kept);
  if (text.length > 6) {
    text = text.slice(0, 6);
    exponent += 1;
  }
  const trim = (number) => (number.includes('.') ? number.replace(/\.?0+$/, '') : number);
  if (exponent < -4 || exponent >= 6) {
    const sign = exponent < 0 ? '-' : '+';
    return `${trim(`${text[0]}.${text.slice(1)}`)}e${sign}${String(Math.abs(exponent)).padStart(2, '0')}`;
  }
  if (exponent < 0) return trim(`0.${'0'.repeat(-exponent - 1)}${text}`);
  return trim(`${text.slice(0, exponent + 1)}.${text.slice(exponent + 1)}`);
}

/** The reason to block `command`, or null. The first match wins. */
export function check(command, cwd) {
  const bare = command.replace(QUOTED, "''");
  let total = 0;
  for (const [, number, unit] of bare.matchAll(SLEEP)) {
    const seconds = Number(asciiDigits(number)) * SLEEP_UNIT[unit];
    if (seconds > SLEEP_LIMIT_S) {
      return (
        `sleep ${number}${unit} is over 60 s: run the command in the background and wait ` +
        'for its completion notification, or poll with a bound (sleep 60 or less, then tail -n)'
      );
    }
    total += seconds;
  }
  if (total > SLEEP_LIMIT_S) {
    return (
      `sleep adds up to ${general(total)} s (over 60 s): poll with an exit condition instead, e.g. ` +
      'for i in $(seq 12); do grep -q DONE FILE && break; sleep 5; done; tail -n 5 FILE, ' +
      'or run the command in the background and wait for its completion notification'
    );
  }
  if (TAIL_FOLLOW.test(bare)) return 'tail -f never exits: poll with a bound (sleep 60 or less, then tail -n)';
  if (TIER_FULL.test(bare)) {
    return '--tier full runs only when Em asks for it; lanes run scoped checks, the coordinator runs mise run test';
  }
  if (FULL_TEST.test(bare)) {
    return 'test:full runs only when Em asks for it; lanes run scoped checks, the coordinator runs mise run test';
  }
  if (ALL_AFFECTED.test(bare)) {
    return (
      '--all-affected runs every affected device test, not the ones the change selects: ' +
      'run mise run test:changed and the device command it prints'
    );
  }
  if (MERGE_GATE.test(bare)) {
    const marker = deviceWindow(cwd);
    if (marker) {
      return (
        `the merge gate would start device runs while ${marker} marks a device window: ` +
        'run node tools/nx/gate.mjs --level test, or wait until the window closes (docs/TESTING.md)'
      );
    }
  }
  const reason = logRead(bare);
  if (reason) return reason;
  let at = cwd;
  for (const segment of command.split(SEGMENT_SPLIT)) {
    // Leading NAME=value assignments are not part of the command.
    const words = commandWords(segment);
    if (!words?.length) continue;
    if (words[0] === 'cd' && words.length > 1) {
      at = joinPath(at, words[1]); // best effort; an absolute DIR replaces it
      continue;
    }
    if (
      (words.includes('run-many') || words.includes('affected')) &&
      DEVICE_TARGET.test(segment) &&
      !PROJECTS_FLAG.test(segment)
    ) {
      return (
        'test-device targets without -p run every project that has them: ' +
        'name the projects (-p), or run mise run test:changed and the command it prints'
      );
    }
    const args = runnerArgs(words);
    if (args === null) continue;
    let skip = false;
    for (const arg of args) {
      if (skip) {
        skip = false;
        continue;
      }
      if (arg.startsWith('-')) {
        skip = VALUE_OPTS.has(arg);
        continue;
      }
      if (isDirectory(joinPath(at, arg.split('::', 1)[0]))) {
        return `pytest on a directory (${arg}) runs every file in it: run mise run test:changed, or name the test files`;
      }
    }
  }
  return null;
}

const allow = { code: 0, stdout: '', stderr: '' };
// the spacing of Python's json.dumps
const askJson = (reason) =>
  '{"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "ask", ' +
  `"permissionDecisionReason": ${JSON.stringify(reason)}}}\n`;

/** The hook's answer to the bytes of one event: exit status, stdout and stderr. May throw; the caller then lets the command run. */
export function answer(input) {
  let event;
  try {
    event = parseHookInput(input);
  } catch {
    return allow;
  }
  if (!isObject(event) || event.tool_name !== 'Bash') return allow;
  const toolInput = get(event, 'tool_input', {});
  if (!isObject(toolInput)) return allow;
  const command = get(toolInput, 'command');
  if (typeof command !== 'string' || !command) return allow;
  const given = get(event, 'cwd');
  const empty = !given || (typeof given === 'object' && Object.keys(given).length === 0);
  if (!empty && typeof given !== 'string') return allow;
  const cwd = purePath(empty ? process.cwd() : given);
  // before DIGI_GUARD=off: no session lifts this one for itself
  const wide = needsEm(command, cwd);
  if (wide) return { ...allow, stdout: askJson(`agent_guard: only Em starts ${wide}`) };
  if (GUARD_OFF.test(command)) return allow;
  const reason = check(command, cwd);
  if (!reason) return allow;
  return {
    code: 2,
    stdout: '',
    stderr: printable(`agent_guard: ${reason} (prefix DIGI_GUARD=off only if the coordinator really means it)\n`),
  };
}
