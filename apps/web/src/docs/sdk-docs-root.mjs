import { fileURLToPath } from 'node:url';

/** Where `sdkdocs` writes the generated pages (repository `out/sdk-docs`), relative to apps/web. */
export const sdkDocsRoot = fileURLToPath(new URL('../../../../out/sdk-docs', import.meta.url));
