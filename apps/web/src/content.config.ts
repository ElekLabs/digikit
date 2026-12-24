import { defineCollection } from 'astro:content';
import { glob } from 'astro/loaders';
import { z } from 'astro/zod';
import { sdkDocsRoot } from './docs/sdk-docs-root.mjs';

// The SDK pages are generated Markdown (`mise run sdk:docs`, the Nx target @digi/sdkdocs:docs) outside src: the entry id is the page's path without `.md`.
const sdkDocs = defineCollection({
  loader: glob({
    pattern: '**/*.md',
    base: sdkDocsRoot,
    generateId: ({ entry }) => entry.replace(/\.md$/, ''),
  }),
  schema: z.object({
    title: z.string(),
    header: z.string().optional(),
    symbols: z.array(z.string()).optional(),
    area: z.string().optional(),
    tier: z.string().optional(),
    group: z.string().optional(),
    generated: z.boolean().optional(),
    hidden: z.boolean().optional(),
    order: z.number(),
    kind: z.enum(['index', 'header', 'overview']),
  }),
});

export const collections = { sdkDocs };
