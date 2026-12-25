import { beforeAll, describe, expect, it } from 'vitest';
import type { Parser } from 'web-tree-sitter';
import { checkSiteLinks, createCParser, extractHeader, renderSite, type HeaderDoc } from '../src/index.ts';

let parser: Parser;
let headers: HeaderDoc[];
beforeAll(async () => {
  parser = await createCParser();
  headers = [
    extractHeader(
      parser,
      'dk/ui/menu.h',
      `/* <dk/ui/menu.h>: menus. */
#ifndef DK_MENU_H
#define DK_MENU_H
/**
 * Opens a menu on a canvas.
 * Uses \`dk_canvas\` and dk_canvas_sub; ignores Canvas and dk_unknown_thing; dk_menu_open stays plain.
 * @param c where to draw
 * @return DK_SHAPE_BOX if drawn
 * @see dk_canvas_sub
 * @see dk_canvas
 * @code
 * dk_menu_open(dk_canvas_get());
 * @endcode
 */
dk_shape dk_menu_open(const dk_canvas *c);
`,
    ),
    extractHeader(
      parser,
      'dk/platform/canvas.h',
      `/* <dk/platform/canvas.h>: the canvas. */
#ifndef DK_CANVAS_H
#define DK_CANVAS_H
/** A canvas. */
typedef struct dk_canvas { int32_t w; } dk_canvas;
/** A sub canvas. */
typedef struct dk_canvas_sub { dk_canvas *parent; } dk_canvas_sub;
/** Shapes. */
typedef enum dk_shape { DK_SHAPE_BOX = 0, DK_SHAPE_FRAME } dk_shape;
`,
    ),
    extractHeader(
      parser,
      'dk/page/page.h',
      `/* <dk/page/page.h>: pages. */\n#ifndef DK_PAGE_H\n#define DK_PAGE_H\n/** Page. */\nint32_t dk_page_count(void);\n`,
    ),
  ];
});

const site = () => renderSite(headers, 'digikit SDK', 'The SDK.');
const file = (name: string) => {
  const f = site().files.get(name);
  if (f === undefined) throw new Error(`no ${name}`);
  return f;
};

describe('indexes', () => {
  it('groups pages by folder, the design system first, each with its summary and a relative link', () => {
    const root = file('index.md');
    const at = (text: string) => root.indexOf(text);
    expect(at('(dk/ui/index.md)')).toBeLessThan(at('(dk/page/index.md)'));
    expect(at('(dk/page/index.md)')).toBeLessThan(at('(dk/platform/index.md)'));
    expect(root).toContain('**[Menu](dk/ui/menu.md)**\n\n  Menus');
  });

  it('lists a folder index with links relative to the folder and back to the root', () => {
    const page = file('dk/ui/index.md');
    expect(page).toContain('[SDK](../../index.md) > Design system');
    expect(page).toContain('**[Menu](menu.md)**\n\n  Menus');
  });
});

describe('page links', () => {
  it('starts a page with a breadcrumb', () => {
    expect(file('dk/ui/menu.md')).toContain('[SDK](../../index.md) > [Design system](index.md) > Menu\n\n# Menu');
  });

  it('links a backticked name and a dk_ word with a relative path and the heading slug', () => {
    const page = file('dk/ui/menu.md');
    expect(page).toContain('[`dk_canvas`](../platform/canvas.md#dk_canvas)');
    expect(page).toContain('[dk_canvas_sub](../platform/canvas.md#dk_canvas_sub)');
  });

  it('links the types of a signature on the line under it, and a return value that is an enum value to its enum', () => {
    const page = file('dk/ui/menu.md');
    expect(page).toContain(
      'Types: [`dk_shape`](../platform/canvas.md#dk_shape), [`dk_canvas`](../platform/canvas.md#dk_canvas)',
    );
    expect(page).toContain('[DK_SHAPE_BOX](../platform/canvas.md#dk_shape)');
  });

  it('does not link a symbol to itself, ordinary words, unknown names or code blocks', () => {
    const page = file('dk/ui/menu.md');
    expect(page).not.toContain('(#dk_menu_open)');
    expect(page).toContain('ignores Canvas and dk_unknown_thing; dk_menu_open stays plain');
    expect(page).toContain('```c\ndk_menu_open(dk_canvas_get());\n```');
  });

  it('links within a page with a bare fragment', () => {
    expect(file('dk/platform/canvas.md')).toContain('[`dk_canvas`](#dk_canvas) `* parent`');
  });

  it('renders @see as a See also list of links', () => {
    expect(file('dk/ui/menu.md')).toContain(
      '#### See also\n\n- [dk_canvas_sub](../platform/canvas.md#dk_canvas_sub)\n- [dk_canvas](../platform/canvas.md#dk_canvas)',
    );
  });
});

describe('llms files', () => {
  it('keeps llms.txt a list of pages and llms-full.txt without links that cannot resolve', () => {
    expect(file('llms.txt')).toContain('- [dk/ui/menu.h](dk/ui/menu.md): Menus');
    expect(file('llms-full.txt')).not.toMatch(/\]\(/);
  });
});

describe('link check', () => {
  it('passes the generated site and fails a link to a page that does not exist', async () => {
    expect(await checkSiteLinks(site().files)).toEqual([]);
    const files = new Map(site().files);
    files.set('bad.md', '[a](nope.md)\n');
    expect((await checkSiteLinks(files)).map((b) => b.file)).toEqual(['bad.md']);
  });
});
