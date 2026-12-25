import { beforeAll, describe, expect, it } from 'vitest';
import type { Parser } from 'web-tree-sitter';
import {
  checkDocs,
  enforcedMissing,
  isDocEnforced,
  createCParser,
  extractHeader,
  renderLlmsTxt,
} from '../src/index.ts';
import { fixtureHeader } from './fixture.ts';

let parser: Parser;
beforeAll(async () => {
  parser = await createCParser();
});

const header = () => extractHeader(parser, 'dk/demo/widget.h', fixtureHeader);
const named = (name: string) => {
  const s = header().symbols.find((x) => x.name === name);
  if (!s) throw new Error(`no symbol ${name}`);
  return s;
};

describe('extractHeader', () => {
  it('reads the page text of a Doxygen @file comment and leaves out the note for maintainers', () => {
    const h = extractHeader(
      parser,
      'dk/demo/lamp.h',
      `/**
 * @file dk/demo/lamp.h
 * The lamp shows one state.
 *
 * Use it for a value that is on or off.
 * - on: lit
 */
/* For maintainers: measured on one device. */
#ifndef DK_LAMP_H
#define DK_LAMP_H
/** Draws the lamp. */
void dk_lamp_draw(void);
#endif
`,
    );
    expect(h.summary).toBe('The lamp shows one state');
    expect(h.doc?.description).toBe('The lamp shows one state.\n\nUse it for a value that is on or off.\n- on: lit');
    expect(h.doc?.notes).toEqual([]);
  });

  it('reads the file comment and its summary', () => {
    const h = header();
    expect(h.summary).toBe('A widget that draws a box');
    expect(h.doc?.description).toContain('Call dk_widget_draw');
    expect(h.parseErrors).toBe(0);
  });

  it('reads a function with a Doxygen block', () => {
    const s = named('dk_widget_draw');
    if (s.kind !== 'function') throw new Error('not a function');
    expect(s.callable.returnType).toBe('int32_t');
    expect(s.callable.params).toEqual([
      { name: 'x', type: 'int32_t' },
      { name: 'shape', type: 'dk_shape' },
    ]);
    expect(s.doc?.description).toBe('Draws a widget.');
    expect(s.doc?.params).toEqual([
      { name: 'x', text: 'left edge, in pixels' },
      { name: 'shape', text: 'which shape to draw' },
    ]);
    expect(s.doc?.returns).toBe('0 on success');
    expect(s.doc?.since).toBe('0.7.0');
    expect(s.doc?.notes).toEqual(['Valid only during draw.']);
    expect(s.doc?.examples).toEqual(['dk_widget_draw(0, DK_SHAPE_BOX);']);
  });

  it('reads function-pointer members and plain data members of a struct', () => {
    const s = named('dk_widget_api');
    if (s.kind !== 'struct') throw new Error('not a struct');
    expect(s.members.map((m) => m.name)).toEqual(['width', 'height', 'text_width', 'undocumented']);
    expect(s.members[1]?.type).toBe('uint32_t');
    const call = s.members[2];
    expect(call?.callable).toEqual({
      returnType: 'int32_t',
      params: [{ name: 'text', type: 'const char *' }],
    });
    expect(call?.doc?.style).toBe('plain');
    expect(call?.doc?.description).toBe('Width of `text` in pixels; 0 for NULL.');
    expect(s.members[3]?.doc).toBeUndefined();
  });

  it('keeps the const of a member type', () => {
    const h = extractHeader(
      parser,
      'dk/demo/names.h',
      `typedef struct dk_names {
    const char *label, *other; /**< Two texts. */
    char const *tail; /**< A text. */
    const int32_t sizes[2]; /**< Sizes. */
    const char *(*line)(uint32_t i); /**< A call. */
} dk_names;
`,
    );
    const s = h.symbols[0];
    if (s?.kind !== 'struct') throw new Error('not a struct');
    expect(s.members.map((m) => m.type)).toEqual([
      'const char *',
      'const char *',
      'char const *',
      'const int32_t [2]',
      expect.stringContaining('(*)'),
    ]);
  });

  it('gives each name of one declaration its own comment', () => {
    const h = extractHeader(
      parser,
      'dk/demo/pair.h',
      `typedef struct dk_pair {
    int16_t min, /**< The lowest. */
        max; /**< The highest. */
} dk_pair;
`,
    );
    const s = h.symbols[0];
    if (s?.kind !== 'struct') throw new Error('not a struct');
    expect(s.members.map((m) => m.doc?.description)).toEqual(['The lowest.', 'The highest.']);
  });

  it('keeps the text after @endcode', () => {
    const h = extractHeader(
      parser,
      'dk/demo/split.h',
      `/**
 * @file dk/demo/split.h
 * The split divides a box.
 *
 * @code
 * split(box);
 * @endcode
 *
 * Rules:
 * - A gap below 0 counts as 0.
 */
`,
    );
    expect(h.doc?.examples).toEqual(['split(box);']);
    expect(h.doc?.description).toBe('The split divides a box.\n\nRules:\n- A gap below 0 counts as 0.');
  });

  it('reads an enum with leading and trailing comments', () => {
    const s = named('dk_shape');
    if (s.kind !== 'enum') throw new Error('not an enum');
    expect(s.doc?.description).toBe('The shapes of a widget.');
    expect(s.members.map((m) => [m.name, m.value, m.doc?.description])).toEqual([
      ['DK_SHAPE_BOX', '0', 'a filled box'],
      ['DK_SHAPE_FRAME', '1', 'An outline.'],
    ]);
  });

  it('reads a plain comment as the description with no tags, and a (void) parameter list as empty', () => {
    const s = named('dk_widget_size');
    if (s.kind !== 'function') throw new Error('not a function');
    expect(s.doc).toMatchObject({
      style: 'plain',
      description: 'Plain comment: becomes the description.',
      params: [],
    });
    expect(s.callable.params).toEqual([]);
    expect(s.signature).toBe('static inline uint32_t dk_widget_size(void)');
  });

  it('keeps the pointer of a pointer-returning function in the return type', () => {
    const s = named('dk_widget_find');
    if (s.kind !== 'function') throw new Error('not a function');
    expect(s.callable.returnType).toBe('void *');
  });
});

describe('checkDocs', () => {
  it('lists symbols without docs and the @param names that are not parameters', () => {
    const check = checkDocs([header()]);
    expect(check.missing.map((m) => m.name)).toEqual(['dk_widget_api', 'width', 'height', 'undocumented']);
    expect(check.mismatches).toEqual([
      {
        header: 'dk/demo/widget.h',
        symbol: 'dk_widget_find',
        param: 'y',
        actual: ['name'],
        line: expect.any(Number),
      },
    ]);
  });
});

describe('rendering', () => {
  it('renders llms.txt as a title, a summary and a link list', () => {
    const text = renderLlmsTxt([header()], 'Demo SDK', 'Headers of the demo.');
    expect(text).toBe(
      '# Demo SDK\n\n> Headers of the demo.\n\n## demo\n\n- [dk/demo/widget.h](dk/demo/widget.md): A widget that draws a box\n',
    );
  });
});

// The pragma ends the file comment, so the comments in these sources are declaration comments.
const body = (source: string) => extractHeader(parser, 'dk/demo/x.h', `#pragma once\n${source}`);

describe('comment attachment', () => {
  const extract = body;
  const docs = (source: string) => extract(source).symbols.map((s) => [s.name, s.doc?.description]);

  it('does not give a trailing comment to the next declaration when the row already has a doc', () => {
    const e = extract('enum e {\n  /** a */ A, /* note */\n  B,\n};\n').symbols[0];
    if (e?.kind !== 'enum') throw new Error('not an enum');
    expect(e.members.map((m) => [m.name, m.doc?.description])).toEqual([
      ['A', 'a'],
      ['B', undefined],
    ]);
  });

  it('drops a comment separated from its declaration by a blank line', () => {
    expect(docs('/* far */\n\nint f(void);\n')).toEqual([['f', undefined]]);
  });

  it('drops a comment with a macro between it and the declaration', () => {
    expect(docs('/* about the macro */\n#define N 4\nint f(void);\n')).toEqual([['f', undefined]]);
  });

  it('reads declarations and comments inside #ifdef and extern "C"', () => {
    const source =
      '#ifdef __cplusplus\nextern "C" {\n#endif\n/* in c++ */\nint f(void);\n#ifdef __cplusplus\n}\n#endif\n';
    expect(docs(source)).toEqual([['f', 'in c++']]);
  });

  it('attaches the first comment after the include guard to the next declaration', () => {
    expect(docs('#ifndef X_H\n#define X_H\n/** First. */\nint f(void);\n#endif\n')).toEqual([['f', 'First.']]);
  });
});

describe('what is skipped', () => {
  const extract = body;

  it('counts macros, data declarations and conditional members, but not an include guard', () => {
    const h = extract(
      '#ifndef X_H\n#define X_H\n#define N 4\n#define MAX(a, b) ((a) > (b) ? (a) : (b))\nextern const int table[4];\nint f(void);\n' +
        'struct s {\n  int a;\n#ifdef DEBUG\n  int b;\n#endif\n};\n#endif\n',
    );
    expect(h.skipped).toEqual({ macros: 2, data: 1, alternatives: 0, bodyConditionals: 1 });
    expect(h.symbols.map((s) => s.name)).toEqual(['f', 's']);
  });

  it('keeps the first branch of an #if and counts the alternative, so no symbol is listed twice', () => {
    const h = extract('#if A\ntypedef int t;\n#else\ntypedef long t;\n#endif\n');
    expect(h.symbols.map((s) => s.name)).toEqual(['t']);
    const t = h.symbols[0];
    expect(t?.kind === 'typedef' && t.aliasOf).toBe('int');
    expect(h.skipped.alternatives).toBe(1);
  });
});

describe('checkDocs on special cases', () => {
  const check = (source: string) => checkDocs([body(source)]);

  it('reports a @param name when the function has unnamed parameters', () => {
    const c = check('/**\n * Takes one.\n * @param x the value\n */\nvoid f(int);\n');
    expect(c.mismatches).toMatchObject([{ symbol: 'f', param: 'x', actual: [] }]);
  });

  it('counts parse errors and totals the skipped items', () => {
    const c = check('#define N 4\nint f(void);\nint ((( broken;\n');
    expect(c.parseErrors).toBeGreaterThan(0);
    expect(c.skipped.macros).toBe(1);
  });
});

describe('enforced docs', () => {
  it('covers a folder by its trailing slash and a header by its exact path', () => {
    const covered = ['dk/ui/', 'dk/platform/canvas.h'];
    expect(isDocEnforced('dk/ui/layout/align.h', covered)).toBe(true);
    expect(isDocEnforced('dk/platform/canvas.h', covered)).toBe(true);
    expect(isDocEnforced('dk/platform/canvas.hh', covered)).toBe(false);
    expect(isDocEnforced('dk/uix/a.h', covered)).toBe(false);
    expect(isDocEnforced('dk/ui/a.h', covered, ['dk/ui/a.h'])).toBe(false);
  });

  it('fails only the missing docs of covered headers', () => {
    const check = checkDocs([header()]);
    expect(check.missing.length).toBeGreaterThan(0);
    expect(enforcedMissing(check, ['dk/demo/']).length).toBe(check.missing.length);
    expect(enforcedMissing(check, ['dk/other/'])).toEqual([]);
  });

  it('does not report the missing docs of an exempt header', () => {
    const check = checkDocs([header()]);
    expect(enforcedMissing(check, ['dk/demo/'], [check.missing[0]?.header ?? ''])).toEqual([]);
  });
});
