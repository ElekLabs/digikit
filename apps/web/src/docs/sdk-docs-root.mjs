import { fileURLToPath } from 'node:url';
import { SDK_DOCS_DIR } from '@digi/sdkdocs';

/** Where `sdkdocs` writes the generated pages, absolute (SDK_DOCS_DIR is relative to the repository root). */
export const sdkDocsRoot = fileURLToPath(new URL(`../../../../${SDK_DOCS_DIR}`, import.meta.url));
