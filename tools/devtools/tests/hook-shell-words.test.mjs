// tools/devtools/hooks/shell-words.mjs: the values here are what Python's shlex gives.
import { describe, expect, it } from 'vitest';
import { punctuationWords, ShellSyntaxError, splitCommand } from '../hooks/shell-words.mjs';

describe('splitCommand', () => {
  it.each([
    ['', []],
    ['  \t\r\n ', []],
    ['a  b\tc\r\nd', ['a', 'b', 'c', 'd']],
    ['a\vb\u00a0c', ['a\vb\u00a0c']],
    ["''", ['']],
    ['a "" b', ['a', '', 'b']],
    [`a'b c'"d e"f`, ['ab cd ef']],
    [`"a\\"b\\\\c\\d\\$e"`, ['a"b\\c\\d\\$e']],
    [`'a\\b'`, ['a\\b']],
    ['a\\ b \\# #c', ['a b', '#', '#c']],
    ['a\\\nb', ['a\nb']],
    ['a;b|c&&d>e', ['a;b|c&&d>e']],
  ])('splits %j', (text, words) => expect(splitCommand(text)).toEqual(words));

  it.each([
    ["a 'b", 'No closing quotation'],
    ['a "b\\"', 'No closing quotation'],
    ['a \\', 'No escaped character'],
    ['a "\\', 'No escaped character'],
  ])('refuses %j', (text, message) => {
    expect(() => splitCommand(text)).toThrow(new ShellSyntaxError(message));
  });
});

describe('punctuationWords', () => {
  it.each([
    ['a;b|c&&d>e', ['a', ';', 'b', '|', 'c', '&&', 'd', '>', 'e']],
    ['(a)<<b', ['(', 'a', ')<<', 'b']],
    ['a ";" x";"y', ['a', ';', 'x;y']],
    ["''|''", ['', '|', '']],
    ['--t=a,b ~/x *.py', ['--t=a,b', '~/x', '*.py']],
    ['a\\;b $(c) `d`', ['a;b', '$', '(', 'c', ')', '`d`']],
    [';"a" ;\\b', [';', 'a', ';', 'b']],
  ])('splits %j', (text, words) => expect(punctuationWords(text)).toEqual({ words, error: null }));

  it('keeps the words before an open quote or a last backslash', () => {
    expect(punctuationWords('a ; b "c d')).toEqual({ words: ['a', ';', 'b'], error: 'No closing quotation' });
    expect(punctuationWords('a \\')).toEqual({ words: ['a'], error: 'No escaped character' });
  });
});
