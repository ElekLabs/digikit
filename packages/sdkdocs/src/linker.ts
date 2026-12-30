import { posix } from 'node:path';
import type { Link, PhrasingContent, RootContent } from 'mdast';
import { parseBlocks } from './markdown-text.ts';
import type { SymbolIndex } from './symbol-index.ts';

const ident = /(?<![\w])([A-Za-z_]\w*)(\(\))?/g;
const sdkPrefix = /^(dk_|DK_)/;
/** A header as comments write it: `<dk/platform/canvas.h>`. */
const include = /<([\w./-]+\.h)>/g;

/** A node kind the switch above does not list: a type error when the mdast union grows. */
const unreachable = (n: never): never => {
  throw new Error(`unlinked markdown node: ${JSON.stringify(n)}`);
};

/** Where `to` (a path under the output folder) is, as a relative link from the page `from`. */
export function relativeLink(from: string, to: string): string {
  return posix.relative(posix.dirname(from), to) || posix.basename(to);
}

/**
 * Turns names of known SDK symbols into relative links to their page and anchor. Without an index (the one-file `llms-full.txt`) it links nothing.
 * `selves` are the names of the symbol being documented: they are never linked, so a symbol does not link to its own definition.
 */
export class Linker {
  /** How many links this linker made. */
  made = 0;

  private readonly index: SymbolIndex | undefined;
  private readonly from: string;

  constructor(index: SymbolIndex | undefined, from: string) {
    this.index = index;
    this.from = from;
  }

  get linking(): boolean {
    return this.index !== undefined;
  }

  /** The link target of `name`, or undefined when it is unknown or one of `selves`. */
  href(name: string, selves: readonly string[]): string | undefined {
    const t = selves.includes(name) ? undefined : this.index?.target(name);
    if (!t) return undefined;
    const page = t.page === this.from ? '' : relativeLink(this.from, t.page);
    return `${page}#${t.slug}`;
  }

  private link(name: string, children: PhrasingContent[], selves: readonly string[]): Link | undefined {
    const url = this.href(name, selves);
    if (!url) return undefined;
    this.made++;
    return { type: 'link', url, children };
  }

  /** Links in prose: `dk_` / `DK_` words, and a backticked name of any known symbol. `any` also links unprefixed known names (for `@see`). */
  private linkNodes(nodes: RootContent[], selves: readonly string[], any: boolean): RootContent[] {
    return nodes
      .map((n) => {
        switch (n.type) {
          case 'text':
            return this.splitIncludes(n.value, selves, any);
          case 'inlineCode': {
            const h = /^<([\w./-]+\.h)>$/.exec(n.value);
            if (h?.[1]) return this.include(h[1]);
            const m = /^([A-Za-z_]\w*)(\(\))?$/.exec(n.value);
            return (m?.[1] ? this.link(m[1], [n], selves) : undefined) ?? n;
          }
          // no text of its own to link, or a link already
          case 'code':
          case 'html':
          case 'link':
          case 'definition':
          case 'break':
          case 'image':
          case 'imageReference':
          case 'thematicBreak':
          case 'yaml':
          case 'footnoteReference':
            return n;
          // the rest hold children: they are walked, the node kept as it is
          case 'blockquote':
          case 'delete':
          case 'emphasis':
          case 'footnoteDefinition':
          case 'heading':
          case 'linkReference':
          case 'list':
          case 'listItem':
          case 'paragraph':
          case 'strong':
          case 'table':
          case 'tableCell':
          case 'tableRow':
            return Object.assign({}, n, { children: this.linkNodes(n.children, selves, any) });
          default:
            return unreachable(n);
        }
      })
      .flat();
  }

  /** `<header>` as inline code, linked when that header has another page. */
  private include(path: string): PhrasingContent {
    const code: PhrasingContent = { type: 'inlineCode', value: `<${path}>` };
    const page = this.index?.headerPage(path);
    if (!page || page === this.from) return code;
    this.made++;
    return { type: 'link', url: relativeLink(this.from, page), children: [code] };
  }

  private splitIncludes(value: string, selves: readonly string[], any: boolean): PhrasingContent[] {
    const out: PhrasingContent[] = [];
    let last = 0;
    for (const m of value.matchAll(include)) {
      out.push(...this.splitText(value.slice(last, m.index), selves, any), this.include(m[1] ?? ''));
      last = m.index + m[0].length;
    }
    out.push(...this.splitText(value.slice(last), selves, any));
    return out;
  }

  private splitText(value: string, selves: readonly string[], any: boolean): PhrasingContent[] {
    const out: PhrasingContent[] = [];
    let last = 0;
    for (const m of value.matchAll(ident)) {
      const name = m[1] ?? '';
      if (!any && !sdkPrefix.test(name)) continue;
      const link = this.link(name, [{ type: 'text', value: m[0] }], selves);
      if (!link) continue;
      if (m.index > last) out.push({ type: 'text', value: value.slice(last, m.index) });
      out.push(link);
      last = m.index + m[0].length;
    }
    if (last < value.length) out.push({ type: 'text', value: value.slice(last) });
    return out;
  }

  /** A description or note: parsed as Markdown, then linked. */
  blocks(markdown: string, selves: readonly string[], any = false): RootContent[] {
    return this.linkNodes(parseBlocks(markdown), selves, any);
  }

  /** Text that stands in a line (a parameter or member description): the children of its paragraph. */
  inline(markdown: string, selves: readonly string[], any = false): PhrasingContent[] {
    const blocks = this.blocks(markdown, selves, any);
    const first = blocks[0];
    return blocks.length === 1 && first?.type === 'paragraph' ? first.children : [{ type: 'text', value: markdown }];
  }

  /** Source text such as a type or signature as inline code; the known names in it become links around their own code span. */
  code(text: string, selves: readonly string[]): PhrasingContent[] {
    const out: PhrasingContent[] = [];
    let pending = '';
    const flush = () => {
      const core = pending.trim();
      if (pending.startsWith(' ')) out.push({ type: 'text', value: ' ' });
      if (core !== '') out.push({ type: 'inlineCode', value: core });
      if (pending.length > 1 && pending.endsWith(' ') && core !== '') out.push({ type: 'text', value: ' ' });
      pending = '';
    };
    let last = 0;
    for (const m of text.matchAll(/(?<![\w])[A-Za-z_]\w*/g)) {
      const link = this.link(m[0], [{ type: 'inlineCode', value: m[0] }], selves);
      if (!link) continue;
      pending += text.slice(last, m.index);
      flush();
      out.push(link);
      last = m.index + m[0].length;
    }
    pending += text.slice(last);
    flush();
    return out.length > 0 ? out : [{ type: 'inlineCode', value: text }];
  }

  /** The known symbol names that appear in a signature, for the line under a code block. */
  namesIn(text: string, selves: readonly string[]): string[] {
    const names = [...text.matchAll(/(?<![\w])[A-Za-z_]\w*/g)].map((m) => m[0]);
    return [...new Set(names)].filter((n) => this.index?.target(n) && !selves.includes(n));
  }

  /** A link to a known name, or undefined. */
  to(name: string, selves: readonly string[] = []): Link | undefined {
    return this.link(name, [{ type: 'inlineCode', value: name }], selves);
  }
}
