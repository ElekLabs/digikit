import { docsSchema } from '@astrojs/starlight/schema';
import { defineCollection } from 'astro:content';
import { glob } from 'astro/loaders';
import { z } from 'astro/zod';
import { sdkDocsRoot } from './docs/sdk-docs-root.mjs';
import { sdkRoute } from './docs/sdk-route.mjs';

// Starlight's `docs` collection. The SDK pages are generated Markdown (`mise run sdk:docs`, the Nx target @digi/sdkdocs:docs) outside src, so the
// glob loader reads them; the entry id is the page's route (`docs/sdk/...`, sdk-route.mjs). The hand-written pages are in src/pages/docs.
const docs = defineCollection({
  loader: glob({
    pattern: '**/*.md',
    base: sdkDocsRoot,
    generateId: ({ entry }) => `docs/sdk/${sdkRoute(entry.replace(/\.md$/, ''))}`.replace(/\/$/, ''),
  }),
  schema: docsSchema({
    extend: z.object({
      header: z.string().optional(),
      symbols: z.array(z.string()).optional(),
      area: z.string().optional(),
      tier: z.string().optional(),
      group: z.string().optional(),
      generated: z.boolean().optional(),
      hidden: z.boolean().optional(),
      // optional: Starlight checks the hand-written pages (StarlightPage) against this schema too
      order: z.number().optional(),
      kind: z.enum(['index', 'header', 'overview']).optional(),
    }),
  }),
});

export const collections = { docs };
