import { createApp, type Stories } from './app.ts';

const app = createApp(document, {
  load: async () => {
    const res = await fetch('/stories.json', { cache: 'no-store' });
    if (!res.ok) throw new Error(res.statusText);
    return (await res.json()) as Stories;
  },
  imageUrl: (kind, device, name) => `/img/${kind}/${device}/${name}.png?t=${Date.now()}`,
  glyphSheetUrl: (group) => `/img/glyphs/${group}.png?t=${Date.now()}`,
  onChange: (listener) => import.meta.hot?.on('stories:update', listener),
});
await app.load();
