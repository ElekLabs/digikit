import type { ListItem, PhrasingContent, RootContent } from 'mdast';
import type { Callable } from './callable.ts';
import type { DocComment } from './doc-comment.ts';
import type { DocSymbol } from './doc-symbol.ts';
import type { HeaderDoc } from './header-doc.ts';
import { firstSentence, summaryOf } from './first-sentence.ts';
import { placeOf, frontMatter } from './front-matter.ts';
import { Linker, relativeLink } from './linker.ts';
import { printMarkdown } from './markdown-text.ts';
import { sectionsOf, titleOf } from './page-layout.ts';
import { folderOf, isGenerated } from './page-folder.ts';
import { pagePath } from './page-path.ts';
import { sentenceCase } from './readable-name.ts';
import { folderTrail } from './site-index.ts';
import type { StoryEntry } from './story-manifest.ts';
import type { StoryImages } from './story-images.ts';
import type { SymbolIndex } from './symbol-index.ts';

export { pagePath };

const text = (value: string): PhrasingContent => ({ type: 'text', value });
const code = (value: string): PhrasingContent => ({ type: 'inlineCode', value });
const para = (children: PhrasingContent[]): RootContent => ({ type: 'paragraph', children });
const item = (children: PhrasingContent[]): ListItem => ({
  type: 'listItem',
  spread: false,
  children: [{ type: 'paragraph', children }],
});
const list = (items: ListItem[]): RootContent => ({ type: 'list', ordered: false, spread: false, children: items });
const heading = (depth: 1 | 2 | 3 | 4, children: PhrasingContent[]): RootContent => ({
  type: 'heading',
  depth,
  children,
});
/** A list item of a name on its own line and the text under it. */
const entry = (name: PhrasingContent[], text_: PhrasingContent[]): ListItem => ({
  type: 'listItem',
  spread: true,
  children: [name, text_].filter((c) => c.length > 0).map((children) => ({ type: 'paragraph', children })),
});
const block = (name: string, items: ListItem[]): RootContent[] => [
  heading(4, [text(name)]),
  { type: 'list', ordered: false, spread: true, children: items },
];
const oneLine = (s: string) => s.replace(/\n/g, ' ');

/** How the story images appear: `embed` as Markdown images (the pages), `text` as their captions (llms-full.txt, which holds no images). */
export interface Shots {
  stories: StoryImages;
  mode: 'embed' | 'text';
}

/** One story: its image(s) side by side, then its caption (with the device ids when the images differ per device). */
function figure(story: StoryEntry, shots: Shots, caption = story.caption, from = ''): RootContent[] {
  const label = sentenceCase(caption);
  if (shots.mode === 'text') return [para([text(`Screenshot: ${label}`)])];
  const images = shots.stories.images(story);
  if (images.length === 0) return [];
  const alt = (devices: string[]) => (images.length > 1 ? `${label} (${devices.join(', ')})` : label);
  const row = images.flatMap((im, i): PhrasingContent[] => [
    ...(i > 0 ? [text(' ')] : []),
    { type: 'image', url: relativeLink(from, im.asset), alt: alt(im.devices) },
  ]);
  const devices = images.length > 1 ? ` (${images.flatMap((im) => im.devices).join(', ')})` : '';
  return [para(row), para([text(`${label}${devices}`)])];
}

function explicitImages(doc: DocComment | undefined, shots: Shots | undefined, from: string): RootContent[] {
  return doc && shots ? doc.images.flatMap((i) => figure(shots.stories.story(i.story), shots, i.caption, from)) : [];
}

function description(doc: DocComment | undefined, l: Linker, selves: string[]): RootContent[] {
  return doc && doc.description !== '' ? l.blocks(sentenceCase(doc.description), selves) : [];
}

function callableNodes(
  doc: DocComment | undefined,
  callable: Callable | undefined,
  l: Linker,
  selves: string[],
): RootContent[] {
  const out: RootContent[] = [];
  const prose = (value: string) => l.inline(sentenceCase(oneLine(value)), selves);
  if (doc && doc.params.length > 0)
    out.push(
      ...block(
        'Parameters',
        doc.params.map((p) => entry([code(p.name)], prose(p.text))),
      ),
    );
  else if (callable?.params.some((p) => p.name !== undefined))
    out.push(
      ...block(
        'Parameters',
        callable.params.map((p) => entry([code(p.name ?? p.type)], l.code(p.type, selves))),
      ),
    );
  if (doc?.returns) out.push(heading(4, [text('Returns')]), para(prose(doc.returns)));
  return out;
}

function tagNodes(doc: DocComment | undefined, l: Linker, selves: string[]): RootContent[] {
  if (!doc) return [];
  return [
    ...(doc.since ? [para([text(`Since ${doc.since}`)])] : []),
    ...doc.notes.map((n): RootContent => ({
      type: 'blockquote',
      children: l.blocks(sentenceCase(n), selves) as never,
    })),
    ...(doc.see.length > 0
      ? [heading(4, [text('See also')]), list(doc.see.map((s) => item(l.inline(oneLine(s), selves, true))))]
      : []),
    ...doc.examples.map((e): RootContent => ({ type: 'code', lang: 'c', value: e })),
  ];
}

/** The line under a signature that links the SDK types it mentions (a code block cannot hold links). */
function typesLine(signature: string, l: Linker, selves: string[]): RootContent[] {
  const links = l.namesIn(signature, selves).flatMap((n) => l.to(n, selves) ?? []);
  if (links.length === 0) return [];
  return [para([text('Types: '), ...links.flatMap((k, i) => (i === 0 ? [k] : [text(', '), k]))])];
}

function symbolNodes(s: DocSymbol, l: Linker, shots: Shots | undefined, from: string): RootContent[] {
  const out: RootContent[] = [{ type: 'heading', depth: 3, children: [code(s.name)] }];
  switch (s.kind) {
    case 'function':
      out.push({ type: 'code', lang: 'c', value: s.block }, ...typesLine(s.signature, l, [s.name]));
      out.push(...description(s.doc, l, [s.name]), ...callableNodes(s.doc, s.callable, l, [s.name]));
      break;
    case 'typedef': {
      const sig = `typedef ${s.aliasOf} ${s.name};`;
      out.push({ type: 'code', lang: 'c', value: s.block }, ...typesLine(sig, l, [s.name]));
      out.push(...description(s.doc, l, [s.name]), ...callableNodes(s.doc, s.callable, l, [s.name]));
      break;
    }
    case 'struct':
      out.push(...description(s.doc, l, [s.name]));
      if (s.members.length > 0)
        out.push(
          ...block(
            'Members',
            s.members.map((m) => {
              const selves = [s.name, m.name];
              const desc = m.doc?.description ? l.inline(sentenceCase(oneLine(m.doc.description)), selves) : [];
              return entry(l.code(m.callable ? m.signature : `${m.type} ${m.name}`, selves), desc);
            }),
          ),
        );
      break;
    case 'enum':
      out.push(...description(s.doc, l, [s.name]));
      if (s.members.length > 0)
        out.push(
          ...block(
            'Values',
            s.members.map((m) => {
              const selves = [s.name, m.name];
              const desc = m.doc?.description ? l.inline(sentenceCase(oneLine(m.doc.description)), selves) : [];
              return entry([code(`${m.name}${m.value ? ` = ${m.value}` : ''}`)], desc);
            }),
          ),
        );
      break;
  }
  out.push(...explicitImages(s.doc, shots, from), ...tagNodes(s.doc, l, [s.name]));
  return out;
}

/** The longest sentence that the summary line takes, in characters of the comment: about two lines of the page. */
const LEAD_MAX = 200;

/**
 * The summary line, and the description without it. When the description starts with the sentence that the summary shortens (it has more after a
 * colon, or a parenthetical), the whole sentence is the summary line, so that it is not said twice; a sentence longer than `LEAD_MAX` stays in the
 * text and the page has no summary line.
 */
function intro(header: HeaderDoc, l: Linker): { summary: RootContent[]; description: RootContent[] } {
  const full = sentenceCase(header.doc?.description ?? '');
  const first = firstSentence(full);
  const repeats = header.summary !== '' && summaryOf(first) === header.summary;
  const long = repeats && first.length > LEAD_MAX;
  const summary = long ? '' : repeats ? oneLine(first) : header.summary && `${header.summary}.`;
  const rest = repeats && !long ? full.slice(first.length).trimStart() : full;
  return {
    summary: summary ? [para(l.inline(summary, []))] : [],
    description: rest ? l.blocks(sentenceCase(rest), []) : [],
  };
}

function bodyNodes(header: HeaderDoc, l: Linker, shots?: Shots): RootContent[] {
  const { functions, types } = sectionsOf(header);
  const from = pagePath(header);
  const found = shots?.stories.forHeader(header);
  const placed = new Set(
    [header.doc, ...header.symbols.map((s) => s.doc)].flatMap((d) => d?.images.map((i) => i.story) ?? []),
  );
  const unplaced = (found?.examples ?? []).filter((g) => !placed.has(g.name));
  const contract = found?.contract && !placed.has(found.contract.name) ? found.contract : undefined;
  // the example at the top; a header with a contract story only shows that one there
  const [first = contract, ...others] = unplaced;
  const test = first === contract ? undefined : contract;
  const { summary, description: about } = intro(header, l);
  const out: RootContent[] = [
    heading(1, [text(titleOf(header))]),
    ...summary,
    { type: 'code', lang: 'c', value: `#include <${header.path}>` },
    ...(shots && first ? figure(first, shots, undefined, from) : []),
    ...about,
    ...explicitImages(header.doc, shots, from),
  ];
  if (shots && others.length > 0)
    out.push(heading(2, [text('Examples')]), {
      type: 'list',
      ordered: false,
      spread: true,
      children: others.map((g) => ({
        type: 'listItem',
        spread: true,
        children: figure(g, shots, undefined, from) as never,
      })),
    });
  if (functions.length > 0)
    out.push(heading(2, [text('Functions')]), ...functions.flatMap((s) => symbolNodes(s, l, shots, from)));
  if (types.length > 0) out.push(heading(2, [text('Types')]), ...types.flatMap((s) => symbolNodes(s, l, shots, from)));
  if (shots && test) out.push(heading(2, [text('Test picture')]), ...figure(test, shots, undefined, from));
  return out;
}

/** The page body with no links and no breadcrumb (`llms-full.txt` joins pages into one file, where relative links would not resolve): names stay plain. */
export function renderBody(header: HeaderDoc, stories?: StoryImages): string {
  return printMarkdown(
    bodyNodes(header, new Linker(undefined, pagePath(header)), stories && { stories, mode: 'text' }),
  );
}

/** The line above the title: the root index, the folder indexes, the page. */
function breadcrumb(header: HeaderDoc): RootContent {
  const from = pagePath(header);
  return para([
    { type: 'link', url: relativeLink(from, 'index.md'), children: [text('SDK')] },
    ...folderTrail(from, folderOf(header)),
    text(` > ${titleOf(header)}`),
  ]);
}

/** The result of rendering one page: its Markdown and the number of cross-links in it. */
export interface RenderedPage {
  markdown: string;
  links: number;
}

/** The Markdown page of one header: front matter, breadcrumb, then the body with every known SDK name linked through `index`. */
export function renderPageWith(header: HeaderDoc, index: SymbolIndex, order = 1, stories?: StoryImages): RenderedPage {
  const l = new Linker(index, pagePath(header));
  const front = frontMatter({
    title: titleOf(header),
    header: header.path,
    symbols: header.symbols.map((s) => s.name),
    ...placeOf(folderOf(header)),
    ...(isGenerated(header) && folderOf(header).split('/').includes('gen') ? { generated: true } : {}),
    order,
    kind: 'header',
  });
  const body = printMarkdown([breadcrumb(header), ...bodyNodes(header, l, stories && { stories, mode: 'embed' })]);
  return { markdown: `${front}${body}`, links: l.made };
}
