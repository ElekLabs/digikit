import { describe, expect, it } from 'vitest';
import { frontMatter, readFrontMatter } from '../src/front-matter.ts';

describe('front matter', () => {
  it('reads back the fields it wrote, without the undefined ones', () => {
    const fields = { title: 'Ports: "in" and out', order: 3, generated: true, kind: 'header', tier: undefined };
    const page = `${frontMatter(fields)}Text\n---\nmore: 1\n`;
    expect(readFrontMatter(page)).toEqual({ title: 'Ports: "in" and out', order: 3, generated: true, kind: 'header' });
  });

  it('has no fields for a page without a block', () => {
    expect(readFrontMatter('# Title\n')).toEqual({});
  });
});
