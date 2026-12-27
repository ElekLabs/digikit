// The one command splitter of the agent hooks: what Python's shlex gives in the two forms the hooks used before they moved here,
// `shlex.split(text)` (splitCommand) and `shlex.shlex(text, posix=True, punctuation_chars=True)` with `whitespace_split` on and no
// comments (punctuationWords). The state machine is shlex.read_token with the branches that neither form reaches left out, so the
// oddities stay: `#` is a word character, only space, tab, CR and LF separate words, and a backslash-newline keeps the newline.

const WHITESPACE = ' \t\r\n';
const QUOTES = '\'"';
const PUNCTUATION = '();<>|&';

/** An open quote or a backslash at the end, where shlex raises ValueError. */
export class ShellSyntaxError extends Error {}

class Lexer {
  #text;
  #at = 0;
  #punctuation;
  #pushedBack = '';
  /** ' ' between words, 'a' in a word, 'c' in punctuation, a quote, '\\', or null past the end.
   *  @type {string | null} */
  #state = ' ';
  constructor(text, punctuation) {
    this.#text = text;
    this.#punctuation = punctuation;
  }

  #next() {
    const pushed = this.#pushedBack;
    if (pushed) {
      this.#pushedBack = '';
      return pushed;
    }
    return this.#at < this.#text.length ? this.#text[this.#at++] : '';
  }

  /** The next word, or null at the end. */
  word() {
    let token = '';
    let quoted = false;
    let escapedState = ' ';
    for (;;) {
      const c = this.#next();
      const state = this.#state;
      if (state === null) {
        token = '';
        break;
      } else if (state === ' ') {
        if (!c) {
          this.#state = null;
          break;
        } else if (WHITESPACE.includes(c)) {
          if (token || quoted) break;
        } else if (c === '\\') {
          escapedState = 'a';
          this.#state = c;
        } else if (this.#punctuation.includes(c)) {
          token = c;
          this.#state = 'c';
        } else if (QUOTES.includes(c)) {
          this.#state = c;
        } else {
          token = c;
          this.#state = 'a';
        }
      } else if (state === "'" || state === '"') {
        quoted = true;
        if (!c) throw new ShellSyntaxError('No closing quotation');
        if (c === state) this.#state = 'a';
        else if (c === '\\' && state === '"') {
          escapedState = state;
          this.#state = c;
        } else token += c;
      } else if (state === '\\') {
        if (!c) throw new ShellSyntaxError('No escaped character');
        // inside double quotes only the quote and the backslash are escaped
        if (escapedState === '"' && c !== '\\' && c !== '"') token += '\\';
        token += c;
        this.#state = escapedState;
      } else if (!c) {
        this.#state = null;
        break;
      } else if (WHITESPACE.includes(c)) {
        this.#state = ' ';
        if (token || quoted) break;
      } else if (state === 'c') {
        if (this.#punctuation.includes(c)) token += c;
        else {
          this.#pushedBack = c;
          this.#state = ' ';
          break;
        }
      } else if (QUOTES.includes(c)) {
        this.#state = c;
      } else if (c === '\\') {
        escapedState = 'a';
        this.#state = c;
      } else if (!this.#punctuation.includes(c)) {
        token += c;
      } else {
        this.#pushedBack = c;
        this.#state = ' ';
        if (token || quoted) break;
      }
    }
    return !quoted && token === '' ? null : token;
  }
}

/** `shlex.split(text)`: the words; throws ShellSyntaxError. */
export function splitCommand(text) {
  const lexer = new Lexer(text, '');
  const words = [];
  for (let word = lexer.word(); word !== null; word = lexer.word()) words.push(word);
  return words;
}

/** The words with shell punctuation as words of its own. At an open quote or a last backslash the words before it are kept and
 *  `error` holds the reason. */
export function punctuationWords(text) {
  const lexer = new Lexer(text, PUNCTUATION);
  const words = [];
  try {
    for (let word = lexer.word(); word !== null; word = lexer.word()) words.push(word);
  } catch (error) {
    if (!(error instanceof ShellSyntaxError)) throw error;
    return { words, error: error.message };
  }
  return { words, error: null };
}
