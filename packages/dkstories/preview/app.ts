import { difference } from './diff.ts';

export interface StoryEntry {
  name: string;
  status: 'pass' | 'fail' | 'size' | 'missing' | 'unreadable';
  contract?: string | null;
  golden: boolean;
}
export interface DeviceEntry {
  id: string;
  width: number;
  height: number;
  stories: StoryEntry[];
}
export interface Stories {
  devices: DeviceEntry[];
  running: boolean;
  error: string;
}

/** What the preview takes from its host: the story list, the image URLs and the reload signal (a test gives fakes). */
export interface StoriesHost {
  load(): Promise<Stories>;
  imageUrl(kind: 'golden' | 'actual', device: string, name: string): string;
  onChange(listener: () => void): void;
}

const LABEL: Record<StoryEntry['status'], string> = {
  pass: 'pass',
  fail: 'differs',
  size: 'size differs',
  missing: 'no golden',
  unreadable: 'unreadable golden',
};

function el<K extends keyof HTMLElementTagNameMap>(
  doc: Document,
  tag: K,
  attrs: Record<string, string> = {},
  text = '',
) {
  const e = doc.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  e.textContent = text;
  return e;
}

/** An image as pixels, or undefined when it is not there (no golden, not rendered yet). */
async function pixels(doc: Document, url: string): Promise<ImageData | undefined> {
  const img = doc.createElement('img');
  img.src = url;
  try {
    await img.decode();
  } catch {
    return undefined;
  }
  const canvas = doc.createElement('canvas');
  canvas.width = img.naturalWidth;
  canvas.height = img.naturalHeight;
  const ctx = canvas.getContext('2d')!;
  ctx.drawImage(img, 0, 0);
  return ctx.getImageData(0, 0, canvas.width, canvas.height);
}

function paint(doc: Document, data: ImageData | undefined, scale: number, empty: string) {
  if (!data) return el(doc, 'div', { class: 'none' }, empty);
  const canvas = doc.createElement('canvas');
  canvas.width = data.width;
  canvas.height = data.height;
  canvas.getContext('2d')!.putImageData(data, 0, 0);
  canvas.style.width = `${data.width * scale}px`;
  canvas.style.height = `${data.height * scale}px`;
  return canvas;
}

/** The app object: all page state lives here, nothing at module level. */
export function createApp(doc: Document, host: StoriesHost) {
  let data: Stories = { devices: [], running: false, error: '' };
  let device = '';
  let scale = 3;
  let onlyChanged = false;
  let loadError = '';
  let generation = 0;
  const $ = (id: string) => doc.getElementById(id)!;

  const toolbar = () => {
    const bar = $('toolbar');
    bar.replaceChildren();
    for (const d of data.devices) {
      const b = el(doc, 'button', { class: d.id === device ? 'on' : '' }, d.id);
      b.onclick = () => ((device = d.id), void render());
      bar.append(b);
    }
    for (const n of [1, 2, 3, 4]) {
      const b = el(doc, 'button', { class: n === scale ? 'on' : '' }, `${n}x`);
      b.onclick = () => ((scale = n), void render());
      bar.append(b);
    }
    const only = el(doc, 'button', { class: onlyChanged ? 'on' : '' }, 'differences only');
    only.onclick = () => ((onlyChanged = !onlyChanged), void render());
    bar.append(only);
  };

  const story = async (d: DeviceEntry, s: StoryEntry, mine: number) => {
    const card = el(doc, 'article', { class: 'story', 'data-status': s.status });
    const title = el(doc, 'h3', {}, `${s.name} `);
    title.append(el(doc, 'span', { class: 'status' }, LABEL[s.status]));
    const panes = el(doc, 'div', { class: 'panes' });
    card.append(title, panes);
    const [g, c] = await Promise.all([
      s.golden ? pixels(doc, host.imageUrl('golden', d.id, s.name)) : undefined,
      pixels(doc, host.imageUrl('actual', d.id, s.name)),
    ]);
    if (mine !== generation) return card;
    const diff = g && c && g.width === c.width && g.height === c.height ? difference(g.data, c.data) : undefined;
    const overlay = diff ? new ImageData(diff.pixels, g!.width, g!.height) : undefined;
    for (const [label, image, empty] of [
      ['golden', g, 'no golden'],
      ['current', c, 'not rendered'],
      [
        diff ? `difference (${diff.count} px; blue only golden, red only current)` : 'difference',
        overlay,
        'no comparison',
      ],
    ] as const) {
      const fig = el(doc, 'figure');
      fig.append(paint(doc, image, scale, empty), el(doc, 'figcaption', {}, label));
      panes.append(fig);
    }
    return card;
  };

  const render = async () => {
    generation += 1;
    const mine = generation;
    if (!data.devices.some((d) => d.id === device)) device = data.devices[0]?.id ?? '';
    toolbar();
    const status = $('status');
    status.textContent = loadError || data.error || (data.running ? 'rendering...' : '');
    const d = data.devices.find((x) => x.id === device);
    const shown = (d?.stories ?? []).filter((s) => !onlyChanged || s.status !== 'pass');
    const cards = await Promise.all(shown.map((s) => story(d!, s, mine)));
    if (mine !== generation) return;
    const list = $('stories');
    if (cards.length === 0)
      list.replaceChildren(el(doc, 'p', { class: 'none' }, data.running ? 'rendering...' : 'No stories to show.'));
    else list.replaceChildren(...cards);
  };

  const load = async () => {
    try {
      data = await host.load();
      loadError = '';
    } catch (e) {
      loadError = String(e); // keep the last good list on screen
    }
    await render();
  };

  host.onChange(() => void load());
  return { load };
}
