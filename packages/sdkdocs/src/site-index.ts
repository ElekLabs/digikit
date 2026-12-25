import type { ListItem, PhrasingContent, RootContent } from 'mdast';
import { shownFolder } from './folder-groups.ts';
import type { Folder } from './folder-tree.ts';
import { placeOf, frontMatter } from './front-matter.ts';
import type { HeaderDoc } from './header-doc.ts';
import { Linker, relativeLink } from './linker.ts';
import { printMarkdown } from './markdown-text.ts';
import { folderName, pageNoun } from './readable-name.ts';
import { titleOf } from './page-layout.ts';
import { pagePath } from './page-path.ts';
import type { StoryImages } from './story-images.ts';
import type { SymbolIndex } from './symbol-index.ts';

const text = (value: string): PhrasingContent => ({ type: 'text', value });
const link = (url: string, label: string): PhrasingContent => ({ type: 'link', url, children: [text(label)] });

/** What an overview needs besides its pages: the links of the site and the story pictures. */
export interface Overview {
  index: SymbolIndex;
  stories: StoryImages | undefined;
}

const paragraph = (children: PhrasingContent[]): RootContent => ({ type: 'paragraph', children });

/** The first example picture of a header, linked from the page `from`; none without a story. */
function thumbnail(from: string, h: HeaderDoc, stories: StoryImages | undefined): RootContent[] {
  const found = stories?.forHeader(h);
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
  return card(thumbnail(from, h, o.stories), relativeLink(from, pagePath(h)), titleOf(h), summary);
}

function folderCard(from: string, folder: Folder, o: Overview): ListItem {
  const shown = folder.all.map((h) => thumbnail(from, h, o.stories)).find((p) => p.length > 0) ?? [];
  const count = `${folder.all.length} ${pageNoun(folder.path, folder.all.length)}`;
  return card(shown, relativeLink(from, `${folder.path}/index.md`), folderName(folder.path), [text(count)]);
}

const heading = (depth: 1 | 2, children: PhrasingContent[]): RootContent => ({ type: 'heading', depth, children });
const gallery = (items: ListItem[]): RootContent => ({ type: 'list', ordered: false, spread: true, children: items });

/** The folder names from below `dk/` to `folder`, each a link to its index, for the breadcrumb of the page `from`. */
export function folderTrail(from: string, folder: string): PhrasingContent[] {
  const parts = folder.split('/');
  const folders = parts.length < 2 ? [folder] : parts.slice(1).map((_, i) => parts.slice(0, i + 2).join('/'));
  return folders.flatMap((f) => [text(' > '), link(relativeLink(from, `${f}/index.md`), folderName(f))]);
}

/** `index.md` at the root: a gallery of the pages per folder, each folder heading linking its folder index. */
export function renderRootIndex(folders: readonly Folder[], title: string, summary: string, o: Overview): string {
  const nodes: RootContent[] = [
    heading(1, [text(title)]),
    { type: 'blockquote', children: [{ type: 'paragraph', children: [text(summary)] }] },
  ];
  for (const folder of folders) {
    if (folder.listed.length === 0) continue;
    const trail = folderTrail('index.md', folder.path).slice(1);
    nodes.push(heading(2, trail), gallery(folder.listed.map((h) => pageCard('index.md', h, o))));
  }
  return `${frontMatter({ title, order: 0, kind: 'overview' })}${printMarkdown(nodes)}`;
}

/** `<folder>/index.md`: a breadcrumb back to the root, then a gallery of the folder's subfolders and pages. */
export function renderFolderIndex(
  folder: Folder,
  folders: readonly Folder[],
  order: number | undefined,
  o: Overview,
): string {
  const from = `${folder.path}/index.md`;
  const name = folderName(folder.path);
  const hidden = shownFolder(folder.path) !== folder.path;
  const front = frontMatter({
    title: name,
    ...placeOf(folder.path),
    ...(hidden ? { hidden } : {}),
    order: order ?? 1,
    kind: 'index',
  });
  const below = `${folder.path}/`;
  const subfolders = folders.filter(
    (f) => f.path.startsWith(below) && !f.path.slice(below.length).includes('/') && shownFolder(f.path) === f.path,
  );
  // a folder that no overview lists still shows its own pages at its URL
  const pages = hidden ? folder.headers : folder.listed;
  return (
    front +
    printMarkdown([
      paragraph([
        link(relativeLink(from, 'index.md'), 'SDK'),
        ...folderTrail(from, folder.path).slice(0, -2),
        text(` > ${name}`),
      ]),
      heading(1, [text(name)]),
      gallery([...subfolders.map((f) => folderCard(from, f, o)), ...pages.map((h) => pageCard(from, h, o))]),
    ])
  );
}
