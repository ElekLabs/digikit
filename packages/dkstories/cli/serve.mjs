// The live preview server: Vite over packages/dkstories/preview, with the story data from the renderer and the images from the goldens and out/stories.
// It serves only the preview (no site build). A change to a story or a component header renders again; a change to a golden reloads the images.
import { spawn } from 'node:child_process';
import { existsSync, readFileSync, watch } from 'node:fs';
import path from 'node:path';
import { SECTIONS, classify, COMPONENT_TIERS, declaredStories, discoverComponents } from './components.mjs';
import { glyphSet } from './glyph_set.mjs';
import { golden, out, renderStories, root } from './render.mjs';

function openBrowser(url) {
  const [cmd, ...a] =
    process.platform === 'darwin'
      ? ['open', url]
      : process.platform === 'win32'
        ? ['cmd', '/c', 'start', '', url]
        : ['xdg-open', url];
  spawn(cmd, a, { stdio: 'ignore', detached: true })
    .on('error', () => {})
    .unref();
}

/** The manifest of the renderer with each story's section and component (components.mjs), and the sections in order (the known ones, then any other a story file names). */
function catalogue(manifest, only) {
  const { components } = discoverComponents(root, COMPONENT_TIERS);
  const files = new Map(declaredStories(root).map((s) => [s.name, s.file]));
  const extra = new Set();
  const devices = (manifest.devices ?? []).map((d) => ({
    ...d,
    stories: d.stories
      .filter((s) => !only || s.name.startsWith(only))
      .map((s) => {
        const c = classify(s.name, files.get(s.name) ?? '', components);
        if (!SECTIONS.includes(c.section)) extra.add(c.section);
        return { ...s, ...c };
      }),
  }));
  return { ...manifest, devices, sections: only ? ['scenarios'] : [...SECTIONS, ...extra] };
}

const WATCHED = ['sdk/stories', 'sdk/include/dk', 'sdk/design'];

export async function serve(flags) {
  const { createServer } = await import('vite');
  let state = { running: false, error: '', exit: undefined };
  let again = false;
  let server;
  let glyphs = await glyphSet(path.join(root, 'sdk/design'));
  const push = () => server?.ws.send({ type: 'custom', event: 'stories:update', data: {} });
  // One render at a time; a change that arrives while it runs asks for one more.
  const render = async () => {
    if (state.running) {
      again = true;
      return;
    }
    state = { running: true, error: '', exit: undefined };
    push();
    try {
      const exit = await renderStories('run', {}, 'inherit');
      state = { running: false, error: exit === 2 ? 'the renderer failed (see the terminal)' : '', exit };
    } catch (e) {
      state = { running: false, error: String(e), exit: 2 };
    }
    push();
    if (again) {
      again = false;
      await render();
    }
  };
  const plugin = {
    name: 'stories-dev',
    configureServer(s) {
      s.middlewares.use((req, res, next) => {
        const url = (req.url ?? '').split('?')[0];
        const send = (type, body) => {
          res.setHeader('content-type', type);
          res.setHeader('cache-control', 'no-store');
          res.end(body);
        };
        if (url === '/stories.json') {
          const file = path.join(out, 'manifest.json');
          const manifest = existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : { devices: [] };
          return send(
            'application/json',
            JSON.stringify({
              ...catalogue(manifest, flags.only),
              glyphs: flags.only ? [] : glyphs,
              running: state.running,
              error: state.error,
            }),
          );
        }
        const m = /^\/img\/(golden|actual)\/([^/]+)\/([^/]+)\.png$/.exec(url);
        if (!m) return next();
        const [, kind, device, name] = m;
        const file =
          kind === 'golden' ? path.join(golden, device, `${name}.png`) : path.join(out, device, `${name}.actual.png`);
        if (!file.startsWith(root) || !existsSync(file)) {
          res.statusCode = 404;
          return res.end();
        }
        send('image/png', readFileSync(file));
      });
      let timer;
      for (const dir of WATCHED)
        watch(path.join(root, dir), { recursive: true }, (_event, name) => {
          if (!name) return;
          clearTimeout(timer);
          timer = setTimeout(() => {
            console.log(`changed: ${dir}/${name}`);
            if (dir === 'sdk/design') {
              void glyphSet(path.join(root, 'sdk/design')).then((fresh) => {
                glyphs = fresh;
                push();
              });
            } else if (name.endsWith('.png')) push();
            else if (/\.[ch]$/.test(name)) void render();
          }, 100);
        }).unref();
    },
  };
  server = await createServer({
    root: path.join(root, 'packages/dkstories/preview'),
    configFile: false,
    plugins: [plugin],
    server: { fs: { allow: [root] }, ...(flags.port ? { port: flags.port, strictPort: true } : {}) },
  });
  await server.listen();
  server.printUrls();
  const url = server.resolvedUrls?.local[0];
  if (flags.open && url) openBrowser(url);
  await render();
}
