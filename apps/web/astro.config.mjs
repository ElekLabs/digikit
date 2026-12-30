import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'astro/config';
import solid from '@astrojs/solid-js';
import starlight from '@astrojs/starlight';
import { readyDirs } from '../../tools/nx/ready-dirs.mjs';
import { satteri } from '@astrojs/markdown-satteri';
import { sdkLinks } from './src/docs/remark-sdk-links.mjs';
import { sdkDocsRoot } from './src/docs/sdk-docs-root.mjs';
import { docsSidebar } from './src/docs/sidebar.ts';
import { starlightSelectors } from './src/docs/starlight-selectors.mjs';
import { SITE_SUMMARY, SOCIAL_CARD } from './src/social-card.mjs';
import { SHOW_EMULATOR } from './site.config.mjs';

// Dev-only (`apply: 'serve'`): these files are firmware-derived and are never part of a build.
const repoRoot = fileURLToPath(new URL('../..', import.meta.url));
const readyDir = process.env.DIGI_EMU_READY_DIR || readyDirs.dn2;
const localDir = path.resolve(repoRoot, readyDir);
const localFiles = {
  'dsp-image': process.env.DIGI_EMU_DSP_IMAGE || path.join(localDir, 'digi-audio-dn2-image.bin'),
  'dsp-state': process.env.DIGI_EMU_DSP_STATE || path.join(localDir, 'digi-audio-m5.snap.dsp'),
  'cf-snapshot': process.env.DIGI_EMU_CF_SNAPSHOT || path.join(localDir, 'digi-audio-m5.snap'),
  // Used only by the headless bench (`?bench=1`, tools/devtools/browser_bench.mjs): the page cannot pick a file there.
  firmware: process.env.DIGI_EMU_SYX || path.join(repoRoot, 'firmware', 'Digitone_II_OS1.11.syx'),
};
const coupledCore =
  process.env.DIGI_EMU_SHARC_CORE || fileURLToPath(new URL('./.local/emulator-core-sharc.wasm', import.meta.url));
const loopback = new Set(['127.0.0.1', '::1', '::ffff:127.0.0.1']);

// Answers GET (body) and HEAD (headers only) for one file; false when the file is missing.
function sendFile(req, res, file, contentType) {
  let stat;
  try {
    stat = fs.statSync(file);
  } catch {
    return false;
  }
  if (!stat.isFile()) return false;
  res.setHeader('Content-Type', contentType);
  res.setHeader('Cache-Control', 'no-store');
  res.setHeader('Content-Length', String(stat.size));
  if (req.method === 'HEAD') {
    res.end();
    return true;
  }
  fs.createReadStream(file)
    .on('error', () => res.destroy())
    .pipe(res);
  return true;
}

const localInputs = {
  name: 'digi-local-inputs',
  apply: 'serve',
  configureServer(server) {
    // Cross-origin isolation for the dev page, so SharedArrayBuffer works and the
    // coupled core can run its ColdFire and DSP in two workers (runtime.ts `splitAvailable`).
    server.middlewares.use((_req, res, next) => {
      res.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
      res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
      next();
    });
    server.middlewares.use('/__digi-local', (req, res) => {
      if (!loopback.has(req.socket.remoteAddress ?? '')) {
        res.statusCode = 403;
        res.end();
        return;
      }
      if (req.method !== 'GET' && req.method !== 'HEAD') {
        res.statusCode = 405;
        res.end();
        return;
      }
      const key = (req.url ?? '').split('?')[0].replace(/^\/+/, '');
      res.setHeader('Cache-Control', 'no-store');
      if (key === 'manifest') {
        const body = JSON.stringify({
          dspImage: fs.existsSync(localFiles['dsp-image']),
          dspState: fs.existsSync(localFiles['dsp-state']),
          cfSnapshot: fs.existsSync(localFiles['cf-snapshot']),
          firmware: fs.existsSync(localFiles.firmware),
        });
        res.setHeader('Content-Type', 'application/json');
        res.setHeader('Content-Length', String(Buffer.byteLength(body)));
        res.end(req.method === 'HEAD' ? undefined : body);
        return;
      }
      const file = Object.hasOwn(localFiles, key) ? localFiles[key] : undefined;
      if (!file || !sendFile(req, res, file, 'application/octet-stream')) {
        res.statusCode = 404;
        res.end();
      }
    });
    // The coupled core is firmware-derived: served from apps/web/.local, never from public/.
    server.middlewares.use((req, res, next) => {
      if (!(req.url ?? '').split('?')[0].endsWith('/emulator-core-sharc.wasm')) {
        next();
        return;
      }
      if (!loopback.has(req.socket.remoteAddress ?? '')) {
        res.statusCode = 403;
        res.end();
        return;
      }
      if (req.method !== 'GET' && req.method !== 'HEAD') {
        res.statusCode = 405;
        res.end();
        return;
      }
      if (!sendFile(req, res, coupledCore, 'application/wasm')) {
        res.statusCode = 404;
        res.end();
      }
    });
  },
};

// A linked worktree shares node_modules with the main tree; the bench tool lists that tree here so Vite may serve it.
const extraFsAllow = (process.env.DIGI_VITE_FS_ALLOW || '').split(path.delimiter).filter(Boolean);
const server = extraFsAllow.length ? { fs: { allow: [repoRoot, ...extraFsAllow] } } : undefined;

// The emulator page is served by the dev server and, when SHOW_EMULATOR is set, by the build.
const emulatorPage = {
  name: 'digi-emulator-page',
  hooks: {
    'astro:config:setup': ({ command, injectRoute }) => {
      if (command === 'dev' || SHOW_EMULATOR)
        injectRoute({ pattern: '/emulator', entrypoint: './src/emulator-page/emulator.astro' });
    },
    'astro:build:done': ({ dir }) => {
      if (!SHOW_EMULATOR) {
        // They stay in public/ for the dev server's emulator page.
        for (const name of ['emulator-core.wasm', 'coi-serviceworker.js', 'pcm-worklet.js'])
          fs.rmSync(path.join(fileURLToPath(dir), name), { force: true });
      }
    },
  },
};

// The card picture needs an absolute address, so only the published build has one (as on the other pages, Base.astro).
const siteBase = (process.env.DIGI_SITE_BASE ?? '/').replace(/\/?$/, '/');
const card =
  process.env.DIGI_SITE_ORIGIN && new URL(`${siteBase}${SOCIAL_CARD.path}`, process.env.DIGI_SITE_ORIGIN).href;
const cardMeta = card
  ? [
      { property: 'og:image', content: card },
      { property: 'og:image:width', content: SOCIAL_CARD.width },
      { property: 'og:image:height', content: SOCIAL_CARD.height },
      { property: 'og:image:alt', content: SOCIAL_CARD.alt },
      { name: 'twitter:image', content: card },
    ]
  : [];

// The docs section (/docs/) is Starlight: the site's top bar and tokens, the generated SDK pages as its content (content.config.ts).
const override = (name) => `./src/docs/starlight/${name}.astro`;
const docs = starlight({
  title: 'digikit',
  titleDelimiter: '·',
  description: SITE_SUMMARY,
  head: cardMeta.map((attrs) => ({ tag: 'meta', attrs })),
  // the top bar has its own Source link; on a phone Starlight shows this one in its menu
  social: [{ icon: 'github', label: 'Source', href: 'https://github.com/ElekLabs/digikit' }],
  disable404Route: true,
  // previous and next would mostly read "Overview": every folder has one
  pagination: false,
  sidebar: docsSidebar(sdkDocsRoot),
  components: {
    Header: override('Header'),
    Sidebar: override('Sidebar'),
    PageTitle: override('PageTitle'),
    MarkdownContent: override('MarkdownContent'),
    Head: override('Head'),
    Footer: './src/components/SiteFoot.astro',
    ThemeProvider: override('Empty'),
    ThemeSelect: override('Empty'),
  },
  customCss: [
    '@fontsource-variable/archivo/wdth.css',
    '@fontsource/jetbrains-mono/400.css',
    '@fontsource/jetbrains-mono/500.css',
    '@fontsource/silkscreen/400.css',
    '@digi/workbench-core/ui/styles/themes/digikit.css',
    '@digi/workbench-core/ui/styles/palettes/lavender.css',
    '@digi/workbench-core/ui/styles/sitenav.css',
    './src/docs/starlight.css',
  ],
  // heading anchor links on the generated pages too: they are outside src/content/docs
  markdown: { processedDirs: [path.relative(fileURLToPath(new URL('.', import.meta.url)), sdkDocsRoot)] },
  expressiveCode: {
    themes: ['starlight-dark'],
    defaultProps: { wrap: true },
    styleOverrides: {
      borderColor: 'var(--line)',
      borderRadius: 'var(--r-s)',
      codeBackground: 'var(--panel-2)',
      codeFontFamily: 'var(--font-mono)',
      frames: { frameBoxShadowCssValue: 'none' },
    },
  },
});

export default defineConfig({
  // The Pages workflow sets these two; the dev server and local builds stay at the root.
  site: process.env.DIGI_SITE_ORIGIN || undefined,
  base: process.env.DIGI_SITE_BASE || undefined,
  devToolbar: { enabled: false },
  // Starlight would otherwise add its link prefetch script to every page of the site
  prefetch: false,
  integrations: [docs, solid(), emulatorPage, starlightSelectors],
  // the generated SDK pages link each other as relative .md paths; on the site they are routes
  markdown: {
    processor: satteri({ mdastPlugins: [sdkLinks({ root: sdkDocsRoot, base: process.env.DIGI_SITE_BASE ?? '/' })] }),
  },
  // the shared pages are TypeScript and Solid source in a workspace package: the server build bundles them
  vite: { plugins: [localInputs], ssr: { noExternal: ['@digi/workbench-core'] }, ...(server ? { server } : {}) },
});
