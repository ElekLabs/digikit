import type { ListItem, PhrasingContent, RootContent } from 'mdast';
import type { Callable } from './callable.ts';
import type { DocComment } from './doc-comment.ts';
import type { DocSymbol } from './doc-symbol.ts';
import type { HeaderDoc } from './header-doc.ts';
import { areaTierOf, frontMatter } from './front-matter.ts';
import { Linker, relativeLink } from './linker.ts';
import { printMarkdown } from './markdown-text.ts';
import { sectionsOf, titleOf } from './page-layout.ts';
import { folderOf, folderLabel } from './page-folder.ts';
import { pagePath } from './page-path.ts';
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
const oneLine = (s: string) => s.replace(/\n/g, ' ');

function description(doc: DocComment | undefined, l: Linker, selves: string[]): RootContent[] {
  return doc && doc.description !== '' ? l.blocks(doc.description, selves) : [];
}

function callableNodes(
  doc: DocComment | undefined,
  callable: Callable | undefined,
  l: Linker,
  selves: string[],
): RootContent[] {
  const out: RootContent[] = [];
  if (doc && doc.params.length > 0) {
    out.push(para([{ type: 'strong', children: [text('Parameters')] }]));
    out.push(list(doc.params.map((p) => item([code(p.name), text(': '), ...l.inline(oneLine(p.text), selves)]))));
  } else if (callable && callable.params.some((p) => p.name !== undefined)) {
    out.push(para([{ type: 'strong', children: [text('Parameters')] }]));
    out.push(list(callable.params.map((p) => item([code(p.name ?? p.type), text(': '), ...l.code(p.type, selves)]))));
  }
  if (doc?.returns)
    out.push(
      para([{ type: 'strong', children: [text('Returns')] }, text(' '), ...l.inline(oneLine(doc.returns), selves)]),
    );
  return out;
}

function tagNodes(doc: DocComment | undefined, l: Linker, selves: string[]): RootContent[] {
  if (!doc) return [];
  return [
    ...(doc.since ? [para([text(`Since ${doc.since}`)])] : []),
    ...doc.notes.map((n): RootContent => ({ type: 'blockquote', children: l.blocks(n, selves) as never })),
    ...(doc.see.length > 0
      ? [
          para([{ type: 'strong', children: [text('See also')] } as PhrasingContent]),
          list(doc.see.map((s) => item(l.inline(oneLine(s), selves, true)))),
        ]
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

function symbolNodes(s: DocSymbol, l: Linker): RootContent[] {
  const out: RootContent[] = [{ type: 'heading', depth: 3, children: [code(s.name)] }];
  switch (s.kind) {
    case 'function':
      out.push({ type: 'code', lang: 'c', value: s.signature }, ...typesLine(s.signature, l, [s.name]));
      out.push(...description(s.doc, l, [s.name]), ...callableNodes(s.doc, s.callable, l, [s.name]));
      break;
    case 'typedef': {
      const sig = `typedef ${s.aliasOf} ${s.name};`;
      out.push({ type: 'code', lang: 'c', value: sig }, ...typesLine(sig, l, [s.name]));
      out.push(...description(s.doc, l, [s.name]), ...callableNodes(s.doc, s.callable, l, [s.name]));
      break;
    }
    case 'struct':
      out.push(...description(s.doc, l, [s.name]));
      if (s.members.length > 0) {
        out.push(para([{ type: 'strong', children: [text('Members')] }]));
        out.push(
          list(
            s.members.map((m) => {
              const selves = [s.name, m.name];
              const desc = m.doc?.description ? [text(': '), ...l.inline(oneLine(m.doc.description), selves)] : [];
              return item([...l.code(m.callable ? m.signature : `${m.type} ${m.name}`, selves), ...desc]);
            }),
          ),
        );
      }
      break;
    case 'enum':
      out.push(...description(s.doc, l, [s.name]));
      if (s.members.length > 0) {
        out.push(para([{ type: 'strong', children: [text('Values')] }]));
        out.push(
          list(
            s.members.map((m) => {
              const selves = [s.name, m.name];
              const desc = m.doc?.description ? [text(': '), ...l.inline(oneLine(m.doc.description), selves)] : [];
              return item([code(`${m.name}${m.value ? ` = ${m.value}` : ''}`), ...desc]);
            }),
          ),
        );
      }
      break;
  }
  out.push(...tagNodes(s.doc, l, [s.name]));
  return out;
}

function bodyNodes(header: HeaderDoc, l: Linker): RootContent[] {
  const { functions, types } = sectionsOf(header);
  const out: RootContent[] = [
    { type: 'heading', depth: 1, children: [code(titleOf(header))] },
    ...(header.doc && header.doc.description !== '' ? l.blocks(header.doc.description, []) : []),
  ];
  if (functions.length > 0)
    out.push(
      { type: 'heading', depth: 2, children: [text('Functions')] },
      ...functions.flatMap((s) => symbolNodes(s, l)),
    );
  if (types.length > 0)
    out.push({ type: 'heading', depth: 2, children: [text('Types')] }, ...types.flatMap((s) => symbolNodes(s, l)));
  return out;
}

/** The page body with no links and no breadcrumb (`llms-full.txt` joins pages into one file, where relative links would not resolve): names stay plain. */
export function renderBody(header: HeaderDoc): string {
  return printMarkdown(bodyNodes(header, new Linker(undefined, pagePath(header))));
}

/** The line above the title: the root index, the folder index, the page. */
function breadcrumb(header: HeaderDoc): RootContent {
  const from = pagePath(header);
  const folder = folderOf(header);
  const link = (to: string, label: string): PhrasingContent => ({
    type: 'link',
    url: relativeLink(from, to),
    children: [text(label)],
  });
  return para([
    link('index.md', 'SDK'),
    text(' > '),
    link(`${folder}/index.md`, folderLabel(folder)),
    text(` > ${header.path.split('/').pop()}`),
  ]);
}

/** The result of rendering one page: its Markdown and the number of cross-links in it. */
export interface RenderedPage {
  markdown: string;
  links: number;
}

/** The Markdown page of one header: front matter, breadcrumb, then the body with every known SDK name linked through `index`. */
export function renderPageWith(header: HeaderDoc, index: SymbolIndex, order = 1): RenderedPage {
  const l = new Linker(index, pagePath(header));
  const front = frontMatter({
    title: header.path,
    header: header.path,
    symbols: header.symbols.map((s) => s.name),
    ...areaTierOf(folderOf(header)),
    order,
    kind: 'header',
  });
  const body = printMarkdown([breadcrumb(header), ...bodyNodes(header, l)]);
  return { markdown: `${front}${body}`, links: l.made };
}
