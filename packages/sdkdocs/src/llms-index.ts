import { renderBody } from './markdown-page.ts';
import { pagePath } from './page-path.ts';
import type { StoryImages } from './story-images.ts';
import type { HeaderDoc } from './header-doc.ts';

/** The page of `llms.txt` per llmstxt.org: a title, a summary, then one section per header folder listing the pages with a one-line summary. */
export function renderLlmsTxt(headers: readonly HeaderDoc[], title: string, summary: string): string {
  const sections = new Map<string, HeaderDoc[]>();
  for (const h of headers) {
    const dir = h.path.split('/').slice(1, -1).join('/') || 'root';
    sections.set(dir, [...(sections.get(dir) ?? []), h]);
  }
  const lines = [`# ${title}`, '', `> ${summary}`, ''];
  for (const [dir, list] of sections) {
    lines.push(`## ${dir}`, '');
    for (const h of list) lines.push(`- [${h.path}](${pagePath(h)})${h.summary ? `: ${h.summary}` : ''}`);
    lines.push('');
  }
  return `${lines.join('\n').trimEnd()}\n`;
}

/** `llms-full.txt`: every page's body one after the other. */
export function renderLlmsFull(headers: readonly HeaderDoc[], stories?: StoryImages): string {
  return headers.map((h) => renderBody(h, stories)).join('\n---\n\n');
}
