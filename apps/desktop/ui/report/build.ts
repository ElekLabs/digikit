// The report page as one HTML file: script, styles, fonts, themes and palettes inline. One build for both users: the Nx
// target `dsp-report` writes it for the command line, and the app's build takes it as a module (`virtual:dsp-report-page`).
import { fileURLToPath } from 'node:url';
import { build, type InlineConfig, type Plugin, type Rollup } from 'vite';
import solid from 'vite-plugin-solid';

const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));

/** Puts the built script and styles into the page and drops them as files. */
function inline(): Plugin {
  return {
    name: 'inline-page',
    enforce: 'post',
    generateBundle(_, bundle) {
      const page = Object.values(bundle).find((file) => file.fileName === 'index.html');
      if (page?.type !== 'asset') this.error('The report build made no page.');
      let html = String(page.source);
      let scripts = '';
      let styles = '';
      for (const [name, file] of Object.entries(bundle)) {
        if (file.type === 'chunk') scripts += file.code;
        else if (name.endsWith('.css')) styles += String(file.source);
        else continue;
        delete bundle[name];
      }
      // the replacements are functions: a `$` in the code is no pattern
      html = html
        .replace(/<script type="module"[^>]*><\/script>/g, '')
        .replace(/<link rel="stylesheet"[^>]*>/g, '')
        .replace('</head>', () => `<style>${styles}</style></head>`)
        .replace('</body>', () => `<script>${scripts.replace(/<\/script/gi, '<\\/script')}</script></body>`);
      page.source = html;
    },
  };
}

export const reportConfig = (write: boolean): InlineConfig => ({
  configFile: false,
  root: here('.'),
  base: './',
  logLevel: 'warn',
  plugins: [solid(), inline()],
  resolve: { dedupe: ['solid-js'] },
  build: {
    write,
    outDir: '../dist-report',
    emptyOutDir: true,
    target: 'safari16',
    modulePreload: false,
    assetsInlineLimit: () => true,
    rollupOptions: { output: { format: 'iife' } },
  },
});

/** The built page as the module `virtual:dsp-report-page`, whose default export is the HTML. */
export function reportPageModule(): Plugin {
  const id = 'virtual:dsp-report-page';
  return {
    name: 'dsp-report-page',
    resolveId: (source) => (source === id ? `\0${id}` : undefined),
    async load(source) {
      if (source !== `\0${id}`) return;
      const built = (await build(reportConfig(false))) as Rollup.RollupOutput | Rollup.RollupOutput[];
      const files = [built].flat().flatMap((output) => output.output);
      const page = files.find((file) => file.fileName === 'index.html');
      if (page?.type !== 'asset') this.error('The report build made no page.');
      return `export default ${JSON.stringify(String(page.source))};`;
    },
  };
}
