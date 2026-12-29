import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { createCanvas, loadImage } from '@napi-rs/canvas';
import { beforeAll, describe, expect, it } from 'vitest';
import type { Parser } from 'web-tree-sitter';
import {
  createCParser,
  extractHeader,
  groupOfFolder,
  folderName,
  headerName,
  folderTree,
  readableName,
  renderSite,
  sentenceCase,
  storiesOfHeader,
  type HeaderDoc,
  type StoryEntry,
} from '../src/index.ts';
import { StoryImages } from '../src/story-images.ts';

const story = (name: string, section: string, component: string, more: Partial<StoryEntry> = {}): StoryEntry => ({
  name,
  section,
  component,
  caption: `caption of ${name}`,
  contract: false,
  showcase: false,
  canvas: 'page',
  golden: { d: 'g.png' },
  ...more,
});

const stories = [
  story('title-bar-contract', 'components', 'title_bar', { contract: true }),
  story('title-bar-empty', 'components', 'title_bar'),
  story('title-bar-showcase', 'components', 'title_bar', { showcase: true }),
  story('chooser-browser-end', 'scenarios', 'chooser'),
  story('chooser-slots-start', 'scenarios', 'chooser'),
  story('sample-picker-slots-down', 'scenarios', 'other'),
];
const names = (header: string) => storiesOfHeader(stories, header).examples.map((s) => s.name);

describe('the name rule', () => {
  it('gives a component header its component, showcase first, the contract story apart', () => {
    expect(names('dk/ui/components/title_bar.h')).toEqual(['title-bar-showcase', 'title-bar-empty']);
    expect(storiesOfHeader(stories, 'dk/ui/components/title_bar.h').contract?.name).toBe('title-bar-contract');
  });

  it('gives a header the scenarios of the story file with its name, a -start story first', () => {
    expect(names('dk/chooser/chooser.h')).toEqual(['chooser-slots-start', 'chooser-browser-end']);
    expect(names('dk/ui/controls/chooser_view.h')).toEqual(['chooser-slots-start', 'chooser-browser-end']);
  });

  it('gives a header the stories named after its folder and name, and no others', () => {
    expect(names('dk/sample/picker.h')).toEqual(['sample-picker-slots-down']);
    expect(names('dk/sample/pool.h')).toEqual([]);
  });

  it('gives a header without stories those of the header its shared source is built on', () => {
    const on = (header: string) =>
      storiesOfHeader(stories, header, ['dk/core/log.h', 'dk/chooser/chooser.h']).examples.map((s) => s.name);
    expect(on('dk/sample/pool.h')).toEqual(['chooser-slots-start', 'chooser-browser-end']);
    expect(on('dk/sample/picker.h')).toEqual(['sample-picker-slots-down']);
  });
});

let parser: Parser;
let shots: StoryImages;
beforeAll(async () => {
  parser = await createCParser();
  const repo = mkdtempSync(path.join(tmpdir(), 'sdkdocs-'));
  writeFileSync(path.join(repo, 'g.png'), createCanvas(4, 3).toBuffer('image/png'));
  const box = { x: 1, y: 1, width: 3, height: 2 };
  shots = await StoryImages.load({ devices: [{ id: 'd', width: 4, height: 3, page: box }], stories }, repo);
  rmSync(repo, { recursive: true });
});

const bar = () =>
  extractHeader(
    parser,
    'dk/ui/components/title_bar.h',
    `/* <dk/ui/components/title_bar.h>: the title bar (see the strips): it fills a box. See <dk/ui/layout/strips.h> and <stdint.h>. */
#ifndef T_H
#define T_H
/** Draws. */
void dk_title_bar_draw(void);
`,
  );
const strips = () =>
  extractHeader(
    parser,
    'dk/ui/layout/strips.h',
    `/* <dk/ui/layout/strips.h>: strips for <dk/ui/components/title_bar.h> and <dk/ui/layout/strips.h>. */
#ifndef S_H
#define S_H
/** S. */
int dk_strips(void);
`,
  );
const page = (name: string) => renderSite([bar(), strips()], 'SDK', 'The SDK.', shots).files.get(name) ?? '';

describe('a header page', () => {
  it('shows the showcase first and the contract story last', () => {
    const md = page('dk/ui/components/title_bar.md');
    const at = (text: string) => {
      const i = md.indexOf(text);
      expect(i, text).toBeGreaterThanOrEqual(0);
      return i;
    };
    const order = [
      '# Title bar',
      'The title bar (see the strips): it fills a box.',
      '#include <dk/ui/components/title_bar.h>',
      'title-bar-showcase.png',
      'See [',
      '## Examples',
      'title-bar-empty.png',
      '## Functions',
      '## Test picture',
      'title-bar-contract.png',
    ].map(at);
    expect(order).toEqual([...order].toSorted((a, b) => a - b));
  });
});

const sizeOf = async (png: Uint8Array | undefined) => {
  const image = await loadImage(Buffer.from(png ?? []));
  return [image.width, image.height];
};

describe('a story picture', () => {
  it('shows the box of a page story and the whole screen of a screen story, at one scale', async () => {
    const screen = story('wide', 'scenarios', 'wide', { canvas: 'screen', golden: { d: 'w.png' } });
    const repo = mkdtempSync(path.join(tmpdir(), 'sdkdocs-'));
    for (const file of ['g.png', 'w.png'])
      writeFileSync(path.join(repo, file), createCanvas(4, 3).toBuffer('image/png'));
    const box = { x: 1, y: 1, width: 3, height: 2 };
    const manifest = {
      devices: [{ id: 'd', width: 4, height: 3, page: box }],
      stories: [story('boxed', 'x', 'x'), screen],
    };
    const images = await StoryImages.load(manifest, repo);
    rmSync(repo, { recursive: true });
    for (const s of manifest.stories) images.images(s);
    expect(await sizeOf(images.assets().get('assets/boxed.png'))).toEqual([6, 4]);
    expect(await sizeOf(images.assets().get('assets/wide.png'))).toEqual([8, 6]);
  });
});

describe('header links', () => {
  it('links a header that has a page and writes the others as code', () => {
    const md = page('dk/ui/components/title_bar.md');
    expect(md).toContain('[`<dk/ui/layout/strips.h>`](../layout/strips.md)');
    expect(md).toContain('and `<stdint.h>`');
  });

  it('links them in the summaries of an overview, and never a page to itself', () => {
    expect(page('dk/ui/layout/index.md')).toContain('[`<dk/ui/components/title_bar.h>`](../components/title_bar.md)');
    expect(page('dk/ui/layout/strips.md')).toContain('and `<dk/ui/layout/strips.h>`');
  });

  it('shows the example picture on an overview card', () => {
    expect(page('dk/ui/components/index.md')).toContain('](../../../assets/title-bar-showcase.png)');
  });
});

describe('the summary line', () => {
  it('is the first sentence without parentheticals, up to a colon', () => {
    expect(bar().summary).toBe('The title bar');
  });

  it('is shown once: the whole first sentence when the description starts with it', () => {
    expect(page('dk/ui/components/title_bar.md').match(/it fills a box/g)).toHaveLength(1);
  });

  it('is left to the text when that sentence is too long for a line', () => {
    const long = `The list: ${'with many rows and '.repeat(12)}one scroll bar.`;
    const header = extractHeader(parser, 'dk/a/list.h', `/* <dk/a/list.h>: ${long} */\n#ifndef L\n#define L\n#endif\n`);
    const md = renderSite([header], 'SDK', 'The SDK.').files.get('dk/a/list.md') ?? '';
    expect(md.indexOf('#include')).toBeLessThan(md.indexOf('The list:'));
    expect(md.match(/The list/g)).toHaveLength(1);
  });
});

const titles = (headers: HeaderDoc[]) => folderTree(headers, (h) => h.path.includes('/widgets/')).map((f) => f.path);
const bare = (file: string) => extractHeader(parser, file, `/* <${file}>: x. */\n#ifndef X\n#define X\n#endif\n`);

describe('the order of the folders', () => {
  it('puts the design system first, its folders with pictures first, and generated folders last', () => {
    const headers = [
      'dk/core/log.h',
      'dk/dsp_link/gen/imports.h',
      'dk/ui/metrics/a.h',
      'dk/ui/widgets/b.h',
      'dk/ui/ui.h',
    ].map(bare);
    expect(titles(headers)).toEqual([
      'dk/ui',
      'dk/ui/widgets',
      'dk/ui/metrics',
      'dk/dsp_link',
      'dk/dsp_link/gen',
      'dk/core',
    ]);
  });
});

describe('the menu groups', () => {
  it('puts a folder that the table does not have into the last group, Other', () => {
    expect(groupOfFolder('dk/brand_new/gen')).toBe('Other');
    expect(titles(['dk/brand_new/a.h', 'dk/core/log.h'].map(bare))).toEqual(['dk/core', 'dk/brand_new']);
  });

  it('lists a generated page after the hand-written ones of its area, and the glyph type in the design system', () => {
    const tree = folderTree(['dk/design/glyph.h', 'dk/ui/gen/imports.h', 'dk/ui/ui.h'].map(bare), () => false);
    expect(tree.find((f) => f.path === 'dk/ui')?.listed.map((h) => h.path)).toEqual([
      'dk/ui/ui.h',
      'dk/design/glyph.h',
      'dk/ui/gen/imports.h',
    ]);
  });
});

describe('names and signatures', () => {
  it('reads a header or folder name as words', () => {
    expect(['title_bar', 'usb_bulk', 'ui'].map(readableName)).toEqual(['Title bar', 'USB bulk', 'UI']);
    expect(folderName('dk/ui')).toBe('Design system');
    expect(['dk/machines/gen/imports.h', 'dk/ui/gen/imports.h'].map((p) => headerName(p))).toEqual([
      'Machines functions',
      'Design system functions',
    ]);
    expect(headerName('dk/sample/picker.h', ['dk_sample_picker_init', 'dk_sample_picker_fini'])).toBe('Sample picker');
    expect(headerName('dk/sample/pool.h', ['dk_sample_pool_open', 'dk_sample_info'])).toBe('Pool');
  });

  it('gives a first word a capital and leaves an identifier', () => {
    expect(['the box', 'dk_x draws', 'size() of'].map(sentenceCase)).toEqual(['The box', 'dk_x draws', 'size() of']);
  });

  it('puts each parameter of a long signature on its own line, and keeps a short one', () => {
    const header = extractHeader(
      parser,
      'dk/a/f.h',
      `int dk_short(int a, int b);
void dk_a_long_function_name(void (*done)(int a, int b), /* why */ const char *text);
typedef void dk_a_long_callback_name_fn(void *arg, int32_t (*next)(int32_t i), uint32_t n);
`,
    );
    expect(header.symbols.map((x) => (x.kind === 'function' || x.kind === 'typedef' ? x.block : ''))).toEqual([
      'int dk_short(int a, int b)',
      'void dk_a_long_function_name(\n    void (*done)(int a, int b),\n    const char *text)',
      'typedef void dk_a_long_callback_name_fn(\n    void *arg,\n    int32_t (*next)(int32_t i),\n    uint32_t n);',
    ]);
  });
});
