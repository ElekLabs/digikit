// The words of a command line, and the guard's rule against reading a whole test log.
import { asciiDigits, DIGIT, END, isDecimal, isDigit, SPACE, WORD } from './python-text.mjs';
import { splitCommand } from './shell-words.mjs';

const S = `[${SPACE}]`;
const NS = `[^${SPACE}]`;
const re = (source, flags = 'u') => new RegExp(source, flags);

// Test logs are read through `node tools/nx/failures.mjs FILE`, or a bounded head/tail/grep.
const LOG_PATH = re(
  String.raw`(?:^|\/)\.nx\/cache\/terminalOutputs\/|(?:^|\/)out\/runs\/(?:[^\n]*\/)?[^\/]*\.log${END}`,
);
const LOG_LINES_LIMIT = 200;
const LOG_PAGERS = new Set(['cat', 'less', 'more', 'bat']);
const COUNT_FLAG = re(`^-${DIGIT}+$`);
const LINES_FLAG = re(`^-n${NS}+$`);
const ASSIGNMENT = re(`^[A-Za-z_]${WORD}*=`);
const COMMAND_SPLIT = re(String.raw`${S}*(?:&&|\|\||[;\n])${S}*`);

export const baseName = (word) => word.slice(word.lastIndexOf('/') + 1);

/** The words of one command text without its leading NAME=value words; null when it cannot be split. */
export function commandWords(text) {
  let words;
  try {
    words = splitCommand(text);
  } catch {
    return null;
  }
  const first = words.findIndex((word) => !ASSIGNMENT.test(word));
  return first < 0 ? [] : words.slice(first);
}

/** The line count of a head or tail command: null when it has none (10 lines), a huge number when unbounded. Throws where
 *  Python's int() raises. */
function lineCount(args) {
  for (const [i, arg] of args.entries()) {
    let value = null;
    if ((arg === '-n' || arg === '--lines') && i + 1 < args.length) value = args[i + 1];
    else if (arg.startsWith('--lines=')) value = arg.slice(8);
    else if (LINES_FLAG.test(arg)) value = arg.slice(2);
    else if (COUNT_FLAG.test(arg)) value = arg.slice(1);
    if (value === null) continue;
    if (value.startsWith('+') || !isDigit(value)) return 1e9;
    if (!isDecimal(value) || [...value].length > 4300) throw new Error(`invalid line count: ${value}`);
    return Number(asciiDigits(value));
  }
  return null;
}

/** The reason to block a read of a whole test log, or null. */
export function logRead(command) {
  for (const line of command.split(COMMAND_SPLIT)) {
    const stages = line.split('|').map((stage) => commandWords(stage) ?? []);
    for (const [i, words] of stages.entries()) {
      if (!words.length) continue;
      const name = baseName(words[0]);
      const [file] = words.slice(1).filter((word) => LOG_PATH.test(word));
      if (file === undefined) continue;
      if (LOG_PAGERS.has(name)) {
        // `cat LOG | head -n 20` is bounded by the stage after it.
        let bounded = false;
        for (const later of stages.slice(i + 1)) {
          const next = later.length ? baseName(later[0]) : '';
          if (next === 'head' || next === 'tail') {
            const count = lineCount(later.slice(1));
            // 0 lines counts as the default too
            bounded = (count === null || count === 0 ? 10 : count) <= LOG_LINES_LIMIT;
          } else if (next === 'grep' || next === 'rg' || next === 'wc') bounded = true;
        }
        if (!bounded) {
          return `${name} of a whole test log (${file}): node tools/nx/failures.mjs ${file} prints the first failure block`;
        }
      } else if (name === 'head' || name === 'tail') {
        const count = lineCount(words.slice(1));
        if (count !== null && count > LOG_LINES_LIMIT) {
          return (
            `${name} of over ${LOG_LINES_LIMIT} lines of a test log (${file}): ` +
            `node tools/nx/failures.mjs ${file} prints the first failure block`
          );
        }
      }
    }
  }
  return null;
}
