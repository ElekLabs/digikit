import type { ListItem, PhrasingContent, RootContent } from 'mdast';
import { areaTierOf, frontMatter } from './front-matter.ts';
import type { HeaderDoc } from './header-doc.ts';
import { Linker, relativeLink } from './linker.ts';
import { printMarkdown } from './markdown-text.ts';
import { folderLabel, folderOf } from './page-folder.ts';
import { pagePath } from './page-path.ts';
import type { StoryImages } from './story-images.ts';
import type { SymbolIndex } from './symbol-index.ts';

const text = (value: string): PhrasingContent => ({ type: 'text', value });
const link = (url: string, label: string): PhrasingContent => ({ type: 'link', url, children: [text(label)] });
const compare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
const leaf = (path: string) => path.split('/').at(-1) ?? path;

/** What an overview needs besides its pages: the links of the site and the story pictures. */
export interface Overview {
  index: SymbolIndex;
  stories: StoryImages | undefined;
}

/** The headers grouped by folder: folders and pages in path order. */
export function groupByFolder(headers: readonly HeaderDoc[]): Map<string, HeaderDoc[]> {
  const sorted = [...headers].toSorted((a, b) => compare(a.path, b.path));
  const folders = [...new Set(sorted.map(folderOf))].toSorted(compare);
  return new Map(folders.map((f) => [f, sorted.filter((h) => folderOf(h) === f)]));
}

const paragraph = (children: PhrasingContent[]): RootContent => ({ type: 'paragraph', children });

/** The first example picture of a header, linked from the page `from`; none without a story. */
function picture(from: string, h: HeaderDoc, stories: StoryImages | undefined): RootContent[] {
  const found = stories?.forHeader(h.path);
  const story = found?.examples[0] ?? found?.contract;
  const image = story && stories?.images(story)[0];
  return image ? [paragraph([{ type: 'image', url: relativeLink(from, image.asset), alt: story.caption }])] : [];
}

/** One card of a gallery: the picture, the linked name, the one-line summary. */
function card(picture: RootContent[], url: string, name: string, summary: PhrasingContent[]): ListItem {
  return {
    type: 'listItem',
    spread: true,
    children: [
      ...picture,
      paragraph([{ type: 'strong', children: [link(url, name)] }]),
      ...(summary.length > 0 ? [paragraph(summary)] : []),
    ] as never,
  };
}

function pageCard(from: string, h: HeaderDoc, o: Overview): ListItem {
  const linker = new Linker(o.index, from);
  const summary = h.summary ? linker.inline(h.summary, []) : [];
  return card(picture(from, h, o.stories), relativeLink(from, pagePath(h)), leaf(h.path), summary);
}

function folderCard(from: string, folder: string, pages: readonly HeaderDoc[], o: Overview): ListItem {
  const shown = pages.map((h) => picture(from, h, o.stories)).find((p) => p.length > 0) ?? [];
  const count = `${pages.length} ${pages.length === 1 ? 'header' : 'headers'}`;
  return card(shown, relativeLink(from, `${folder}/index.md`), leaf(folder), [text(count)]);
}

const heading = (depth: 1 | 2, children: PhrasingContent[]): RootContent => ({ type: 'heading', depth, children });
const gallery = (items: ListItem[]): RootContent => ({ type: 'list', ordered: false, spread: true, children: items });

/** `index.md` at the root: a gallery of the pages per folder, each folder heading linking its folder index. */
export function renderRootIndex(headers: readonly HeaderDoc[], title: string, summary: string, o: Overview): string {
  const nodes: RootContent[] = [
    heading(1, [text(title)]),
    { type: 'blockquote', children: [{ type: 'paragraph', children: [text(summary)] }] },
  ];
  for (const [folder, pages] of groupByFolder(headers)) {
    nodes.push(
      heading(2, [link(relativeLink('index.md', `${folder}/index.md`), folderLabel(folder))]),
      gallery(pages.map((h) => pageCard('index.md', h, o))),
    );
  }
  return `${frontMatter({ title, order: 0, kind: 'overview' })}${printMarkdown(nodes)}`;
}

/** `<folder>/index.md`: a breadcrumb back to the root, then a gallery of the folder's subfolders and pages. */
export function renderFolderIndex(
  folder: string,
  groups: ReadonlyMap<string, readonly HeaderDoc[]>,
  order: number | undefined,
  o: Overview,
): string {
  const from = `${folder}/index.md`;
  const front = frontMatter({ title: folderLabel(folder), ...areaTierOf(folder), order: order ?? 1, kind: 'index' });
  const subfolders = [...groups].filter(
    ([f]) => f.startsWith(`${folder}/`) && !f.slice(folder.length + 1).includes('/'),
  );
  return (
    front +
    printMarkdown([
      { type: 'paragraph', children: [link(relativeLink(from, 'index.md'), 'SDK'), text(` > ${folderLabel(folder)}`)] },
      heading(1, [text(folderLabel(folder))]),
      gallery([
        ...subfolders.map(([f, pages]) => folderCard(from, f, pages, o)),
        ...(groups.get(folder) ?? []).map((h) => pageCard(from, h, o)),
      ]),
    ])
  );
}
