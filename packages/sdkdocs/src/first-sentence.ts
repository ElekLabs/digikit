import { sentenceCase } from './readable-name.ts';

export const squash = (s: string) => s.replace(/\s+/g, ' ').trim();

/** The text without its parentheticals, however they nest; a code span is kept as it is. */
function withoutParentheses(text: string): string {
  let depth = 0;
  let code = false;
  let out = '';
  for (const c of text) {
    if (c === '`') code = !code;
    if (!code && c === '(') depth++;
    if (depth === 0) out += c;
    if (!code && c === ')' && depth > 0) depth--;
  }
  return squash(out).replace(/ ([,.:;])/g, '$1');
}

/** The start of a description up to its first full stop outside parentheses and code spans, else its first paragraph. */
export function firstSentence(description: string): string {
  const paragraph = description.split(/\n\s*\n/)[0] ?? '';
  let depth = 0;
  let code = false;
  for (let i = 0; i < paragraph.length; i++) {
    const c = paragraph[i];
    if (c === '`') code = !code;
    if (code) continue;
    if (c === '(') depth++;
    if (c === ')' && depth > 0) depth--;
    if (c === '.' && depth === 0 && /^(\s|$)/.test(paragraph.slice(i + 1))) return paragraph.slice(0, i + 1);
  }
  return paragraph;
}

/** The one-line summary: the first sentence without its parentheticals, up to the first colon or semicolon. */
export function summaryOf(description: string): string {
  const first = withoutParentheses(squash(description.split(/\n\s*\n/)[0] ?? ''));
  const sentence = /^(.*?\.)(?:\s|$)/.exec(first)?.[1] ?? first;
  return sentenceCase((sentence.split(/[:;](?=\s)/)[0] ?? '').replace(/\.$/, ''));
}
