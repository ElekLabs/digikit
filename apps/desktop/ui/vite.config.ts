// The desktop app's own frontend (a developer console). It shares the panel, the pages and the native runtime with the
// site through the package @digi/workbench-core.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig, type Plugin } from 'vite';
import solid from 'vite-plugin-solid';
import { reportPageModule } from './report/build';
import { dspTestsModule } from './test-files/build';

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
  plugins: [solid(), inlineBrandMark(), reportPageModule(), dspTestsModule()],
  resolve: { dedupe: ['solid-js'] },
  build: { outDir: 'dist', emptyOutDir: true, target: 'safari16' },
  // The dependency scan starts at the page and at the workers, which the page's imports do not reach: a dependency found later
  // makes Vite optimize again and reload the page.
  optimizeDeps: {
    entries: ['index.html', 'src/**/*-worker.ts', '../../../packages/workbench-core/src/**/*-worker.ts'],
  },
  server: {
    fs: { allow: [here('../../..')] },
    // Tauri dev starts Vite long before the window opens (cargo builds in between): transform the entry graph meanwhile.
    warmup: { clientFiles: ['./src/main.tsx', './src/startup/mount-workbench.tsx', './src/WorkbenchShell.tsx'] },
  },
});
