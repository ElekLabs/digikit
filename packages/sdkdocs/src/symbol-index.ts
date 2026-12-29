import GithubSlugger from 'github-slugger';
import type { HeaderDoc } from './header-doc.ts';
import { headingTexts } from './page-layout.ts';
import { pagePath } from './page-path.ts';

/** Where a symbol is defined: its page and the heading slug (the anchor GitHub and rehype-slug make from the heading). */
export interface SymbolTarget {
  page: string;
  slug: string;
}

/** Every top-level symbol and enum value of the SDK mapped to its page and anchor; an enum value points at its enum's heading. */
export class SymbolIndex {
  private readonly targets = new Map<string, SymbolTarget>();
  private readonly pages = new Map<string, string>();

  constructor(headers: readonly HeaderDoc[]) {
    for (const h of headers) {
      const page = pagePath(h);
      this.pages.set(h.path, page);
      const slugger = new GithubSlugger();
      for (const { text, symbol } of headingTexts(h)) {
        const slug = slugger.slug(text);
        if (!symbol) continue;
        this.add(symbol.name, { page, slug });
        if (symbol.kind === 'enum') for (const m of symbol.members) this.add(m.name, { page, slug });
      }
    }
  }

  private add(name: string, target: SymbolTarget): void {
    if (!this.targets.has(name)) this.targets.set(name, target);
  }

  /** The page of the header `path` (`dk/platform/canvas.h`), when there is one. */
  headerPage(path: string): string | undefined {
    return this.pages.get(path);
  }

  target(name: string): SymbolTarget | undefined {
    return this.targets.get(name);
  }
}
