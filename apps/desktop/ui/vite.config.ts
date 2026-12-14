// The desktop app's own frontend (a developer console). It shares the panel, the pages and the native runtime with the
// site through the package @digi/workbench-core.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig, type Plugin } from 'vite';
import solid from 'vite-plugin-solid';

const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));

/** Inlines the brand mark into the first paint (index.html, `<!--brand-mark-->`), so it shows before any script or request. */
function inlineBrandMark(): Plugin {
  const svg = () =>
    readFileSync(here('../../../packages/workbench-core/ui/brand/digikit.svg'), 'utf8')
      .replace(/<title>.*?<\/title>/s, '')
      .trim();
  return { name: 'inline-brand-mark', transformIndexHtml: (html) => html.replace('<!--brand-mark-->', svg()) };
}

export default defineConfig({
  root: here('.'),
  base: './',
  plugins: [solid(), inlineBrandMark()],
  resolve: { dedupe: ['solid-js'] },
  build: { outDir: 'dist', emptyOutDir: true, target: 'safari16' },
  server: {
    fs: { allow: [here('../../..')] },
    // Tauri dev starts Vite long before the window opens (cargo builds in between): transform the entry graph meanwhile.
    warmup: { clientFiles: ['./src/main.tsx', './src/startup/mount-workbench.tsx', './src/WorkbenchShell.tsx'] },
  },
});
