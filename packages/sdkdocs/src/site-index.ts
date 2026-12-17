import type { ListItem, PhrasingContent, RootContent } from 'mdast';
import { areaTierOf, frontMatter } from './front-matter.ts';
import type { HeaderDoc } from './header-doc.ts';
import { relativeLink } from './linker.ts';
import { printMarkdown } from './markdown-text.ts';
import { folderLabel, folderOf } from './page-folder.ts';
import { pagePath } from './page-path.ts';

const text = (value: string): PhrasingContent => ({ type: 'text', value });
const link = (url: string, label: string): PhrasingContent => ({ type: 'link', url, children: [text(label)] });
const compare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

/** The headers grouped by folder: folders and pages in path order. */
export function groupByFolder(headers: readonly HeaderDoc[]): Map<string, HeaderDoc[]> {
  const sorted = [...headers].toSorted((a, b) => compare(a.path, b.path));
  const folders = [...new Set(sorted.map(folderOf))].toSorted(compare);
  return new Map(folders.map((f) => [f, sorted.filter((h) => folderOf(h) === f)]));
}

function pageItem(from: string, h: HeaderDoc): ListItem {
  const children: PhrasingContent[] = [link(relativeLink(from, pagePath(h)), h.path)];
  if (h.summary) children.push(text(`: ${h.summary}`));
  return { type: 'listItem', spread: false, children: [{ type: 'paragraph', children }] };
}

const heading = (depth: 1 | 2, children: PhrasingContent[]): RootContent => ({ type: 'heading', depth, children });
const bullets = (items: ListItem[]): RootContent => ({ type: 'list', ordered: false, spread: false, children: items });

/** `index.md` at the root: the pages grouped by folder, each with its summary, each folder heading linking its folder index. */
export function renderRootIndex(headers: readonly HeaderDoc[], title: string, summary: string): string {
  const nodes: RootContent[] = [
    heading(1, [text(title)]),
    { type: 'blockquote', children: [{ type: 'paragraph', children: [text(summary)] }] },
  ];
  for (const [folder, pages] of groupByFolder(headers)) {
    nodes.push(
      heading(2, [link(relativeLink('index.md', `${folder}/index.md`), folderLabel(folder))]),
      bullets(pages.map((h) => pageItem('index.md', h))),
    );
  }
  return `${frontMatter({ title, order: 0, kind: 'overview' })}${printMarkdown(nodes)}`;
}

/** `<folder>/index.md`: a breadcrumb back to the root, then the folder's pages with their summaries. */
export function renderFolderIndex(folder: string, pages: readonly HeaderDoc[], order = 1): string {
  const from = `${folder}/index.md`;
  const front = frontMatter({ title: folderLabel(folder), ...areaTierOf(folder), order, kind: 'index' });
  return (
    front +
    printMarkdown([
      { type: 'paragraph', children: [link(relativeLink(from, 'index.md'), 'SDK'), text(` > ${folderLabel(folder)}`)] },
      heading(1, [text(folderLabel(folder))]),
      bullets(pages.map((h) => pageItem(from, h))),
    ])
  );
}
