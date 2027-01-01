/** Syntax colours, from the word lists of the language. */
import { HighlightStyle, StreamLanguage, syntaxHighlighting } from '@codemirror/language';
import type { Extension } from '@codemirror/state';
import { tags } from '@lezer/highlight';
import { BUILTINS, KEYWORDS, TYPE_NAMES } from '@digi/script-lang';

const VALUES = ['true', 'false'];
const BUILTIN_NAMES = new Set(BUILTINS.map((b) => b.name));

const language = StreamLanguage.define<{ depth: number }>({
  startState: () => ({ depth: 0 }),
  token(stream, state) {
    if (stream.match('//')) {
      stream.skipToEnd();
      return 'comment';
    }
    if (stream.match(/^\d+/)) return 'number';
    if (stream.match(/^"[^"]*"?/)) return 'string';
    const word = stream.match(/^[a-zA-Z]\w*/) as RegExpMatchArray | null;
    if (word) {
      const name = word[0];
      if (VALUES.includes(name)) return 'bool';
      if (KEYWORDS.includes(name) || (name === 'choice' && stream.match(/^\s*\(/, false))) return 'keyword';
      // `ctx` is also a variable name, so it is a type only after `:` or `->`
      if ((TYPE_NAMES as readonly string[]).includes(name) && /(?::|->)\s*\w+$/.test(stream.string.slice(0, stream.pos))) {
        return 'typeName';
      }
      return BUILTIN_NAMES.has(name) ? 'builtin' : 'variableName';
    }
    const next = stream.next();
    if (next === '{') state.depth++;
    if (next === '}') state.depth--;
    return null;
  },
  indent: (state, after, context) => (state.depth - (after.startsWith('}') ? 1 : 0)) * context.unit,
  languageData: { commentTokens: { line: '//' }, indentOnInput: /^\s*\}$/ },
  tokenTable: { builtin: tags.standard(tags.variableName) },
});

const colours = HighlightStyle.define([
  { tag: tags.keyword, color: 'var(--action)' },
  { tag: tags.typeName, color: 'var(--teal)' },
  { tag: [tags.number, tags.bool, tags.string], color: 'var(--file-data)' },
  { tag: tags.standard(tags.variableName), color: 'var(--file-services)' },
  { tag: tags.comment, color: 'var(--ink-3)', fontStyle: 'italic' },
]);

export const highlighting: Extension = [language, syntaxHighlighting(colours)];
