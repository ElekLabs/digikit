/** The folder the generated SDK documentation is written to, relative to the repository root. It is in `dist/`, which each lane owns; `out/` is shared across lanes through a symlink and holds no cached target output.
 * packages/sdkdocs/project.json declares the same path as the `docs` target output and cannot import this: keep the two in sync. */
export const SDK_DOCS_DIR = 'dist/sdk-docs';
