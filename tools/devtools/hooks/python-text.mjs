// Python's meaning of the character classes that the hook rules use: the rules were written for Python's `re` and `str`, and
// JavaScript's `\s`, `\w`, `\d` and `$` differ. All are for a regular expression with the `u` flag; SPACE goes inside a `[...]`.

/** `\s` and `str.isspace`: with \x1c-\x1f and \x85, without U+FEFF. */
export const SPACE = String.raw`\t\n\v\f\r\x1c-\x1f \x85\xa0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000`;
// Python 3.12, which the rules were written for, has Unicode 15. These are the letters and digits that Node knows from later versions;
// a command must not pass because one of them stands beside a blocked word.
const LATER_WORD =
  String.raw`\u{88f}\u{c5c}\u{cdc}\u{1c89}-\u{1c8a}\u{a7cb}-\u{a7cf}\u{a7d2}\u{a7d4}\u{a7da}-\u{a7dc}\u{a7f1}` +
  String.raw`\u{105c0}-\u{105f3}\u{10940}-\u{10959}\u{10d40}-\u{10d65}\u{10d6f}-\u{10d85}\u{10ec2}-\u{10ec7}` +
  String.raw`\u{11380}-\u{11389}\u{1138b}\u{1138e}\u{11390}-\u{113b5}\u{113b7}\u{113d1}\u{113d3}` +
  String.raw`\u{116d0}-\u{116e3}\u{11bc0}-\u{11be0}\u{11bf0}-\u{11bf9}\u{11db0}-\u{11ddb}\u{11de0}-\u{11de9}` +
  String.raw`\u{13460}-\u{143fa}\u{16100}-\u{1611d}\u{16130}-\u{16139}\u{16d40}-\u{16d6c}\u{16d70}-\u{16d79}` +
  String.raw`\u{16ea0}-\u{16eb8}\u{16ebb}-\u{16ed3}\u{16ff2}-\u{16ff6}\u{187f8}-\u{187ff}\u{18cff}` +
  String.raw`\u{18d09}-\u{18d1e}\u{18d80}-\u{18df2}\u{1ccf0}-\u{1ccf9}\u{1e5d0}-\u{1e5ed}\u{1e5f0}-\u{1e5fa}` +
  String.raw`\u{1e6c0}-\u{1e6de}\u{1e6e0}-\u{1e6e2}\u{1e6e4}-\u{1e6e5}\u{1e6e7}-\u{1e6ed}\u{1e6f0}-\u{1e6f4}` +
  String.raw`\u{1e6fe}-\u{1e6ff}\u{2b73a}-\u{2b73f}\u{2cea2}-\u{2cead}\u{2ebf0}-\u{2ee5d}\u{323b0}-\u{33479}`;
const LATER_DIGIT =
  String.raw`\u{10d40}-\u{10d49}\u{116d0}-\u{116e3}\u{11bf0}-\u{11bf9}\u{11de0}-\u{11de9}\u{16130}-\u{16139}` +
  String.raw`\u{16d70}-\u{16d79}\u{1ccf0}-\u{1ccf9}\u{1e5f1}-\u{1e5fa}`;

/** One `\w` character (a letter, a number or `_` of any script) and one `\d`: patterns of their own, not for use inside `[...]`. */
export const WORD = String.raw`(?:(?![${LATER_WORD}])[\p{L}\p{N}_])`;
export const DIGIT = String.raw`(?:(?![${LATER_DIGIT}])\p{Nd})`;
/** `$` without the MULTILINE flag: the end, or before a last newline. */
export const END = String.raw`(?=\n?(?![\s\S]))`;

const DECIMAL = /^\p{Nd}$/u;
const ALL_DECIMAL = new RegExp(`^${DIGIT}+$`, 'u');
// str.isdigit is also true for these, which int() refuses
const OTHER_DIGIT =
  /^[\xb2\xb3\xb9\u1369-\u1371\u19da\u2070\u2074-\u2079\u2080-\u2089\u2460-\u2468\u2474-\u247c\u2488-\u2490\u24ea\u24f5-\u24fd\u24ff\u2776-\u277e\u2780-\u2788\u278a-\u2792\u{10a40}-\u{10a43}\u{10e60}-\u{10e68}\u{11052}-\u{1105a}\u{1f100}-\u{1f10a}]$/u;

/** `str.isdecimal`, the digits that int() reads. */
export const isDecimal = (text) => ALL_DECIMAL.test(text);
/** `str.isdigit`. */
export const isDigit = (text) => text !== '' && [...text].every((c) => ALL_DECIMAL.test(c) || OTHER_DIGIT.test(c));

/** The value of a decimal digit of any script: each script's ten digits are one run that starts at its zero. */
function digitValue(c) {
  let zero = c.codePointAt(0);
  while (DECIMAL.test(String.fromCodePoint(zero - 1))) zero -= 1;
  return (c.codePointAt(0) - zero) % 10;
}
/** `text` with every decimal digit as 0 to 9, so that Number() reads it as Python does. */
export const asciiDigits = (text) => text.replace(/\p{Nd}/gu, (c) => String(digitValue(c)));

const BLANK = new RegExp(`^[${SPACE}]*$`, 'u');
const STRIP = new RegExp(`^[${SPACE}]+|(?<![${SPACE}])[${SPACE}]+$`, 'gu');

export const isBlank = (text) => BLANK.test(text);
export const strip = (text) => text.replace(STRIP, '');

/** What Python prints for `text` on stderr: a lone surrogate as `\udxxx`. */
export const printable = (text) =>
  text.replace(/\p{Surrogate}/gu, (c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, '0')}`);
