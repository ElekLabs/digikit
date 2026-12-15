import { catalogue } from './catalogue.ts';
import { difference } from './diff.ts';

export interface StoryEntry {
  name: string;
  status: 'pass' | 'fail' | 'size' | 'missing' | 'unreadable' | 'clipped';
  contract?: string | null;
  /** the one-line caption (sdk/stories/story.h) */
  desc?: string;
  /** the component's showcase story: clean, nothing clipped */
  showcase?: boolean;
  /** pixels the story drew outside its canvas */
  clipped?: number;
  golden: boolean;
  section: string;
  component: string;
}
export interface DeviceEntry {
  id: string;
  width: number;
  height: number;
  stories: StoryEntry[];
}
/** One category of the glyph set as the server drew its contact sheet (/img/glyphs/<group>.png). */
export interface GlyphSheet {
  group: string;
  glyphs: { id: string; kind: string }[];
}
export interface Stories {
  devices: DeviceEntry[];
  glyphSheets?: GlyphSheet[];
  sections: string[];
  running: boolean;
  error: string;
}

/** What the preview takes from its host: the story list, the image URLs and the reload signal (a test gives fakes). */
export interface StoriesHost {
  load(): Promise<Stories>;
  imageUrl(kind: 'golden' | 'actual', device: string, name: string): string;
  glyphSheetUrl(group: string): string;
  onChange(listener: () => void): void;
}

const LABEL: Record<StoryEntry['status'], string> = {
  pass: 'pass',
  fail: 'differs',
  size: 'size differs',
  missing: 'no golden',
  unreadable: 'unreadable golden',
  clipped: 'showcase clipped',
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
  let data: Stories = { devices: [], sections: [], running: false, error: '' };
  let device = '';
  let scale = 3;
  let onlyChanged = false;
  let compare = false;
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
    const only = el(doc, 'button', { class: onlyChanged ? 'on' : '' }, 'changed only');
    only.onclick = () => ((onlyChanged = !onlyChanged), void render());
    const cmp = el(doc, 'button', { class: compare ? 'on' : '' }, 'compare');
    cmp.onclick = () => ((compare = !compare), void render());
    bar.append(only, cmp);
  };

  const story = async (d: DeviceEntry, s: StoryEntry, mine: number) => {
    const card = el(doc, 'article', { class: 'story', 'data-status': s.status });
    const title = el(doc, 'h4', {}, `${s.name} `);
    title.append(el(doc, 'span', { class: 'status' }, LABEL[s.status]));
    if (s.contract) title.append(' ', el(doc, 'span', { class: 'contract' }, 'contract (runs on the device)'));
    const panes = el(doc, 'div', { class: 'panes' });
    card.append(title);
    if (s.desc) card.append(el(doc, 'p', { class: 'desc' }, s.desc));
    card.append(panes);
    const [g, c] = await Promise.all([
      s.golden ? pixels(doc, host.imageUrl('golden', d.id, s.name)) : undefined,
      pixels(doc, host.imageUrl('actual', d.id, s.name)),
    ]);
    if (mine !== generation) return card;
    const diff = g && c && g.width === c.width && g.height === c.height ? difference(g.data, c.data) : undefined;
    const overlay = diff ? new ImageData(diff.pixels, g!.width, g!.height) : undefined;
    // one image by default; the golden and the difference beside it when the story differs (or no golden) or compare is on
    const all = [
      ['golden', g, 'no golden'],
      ['current', c, 'not rendered'],
      [
        diff ? `difference (${diff.count} px; blue only golden, red only current)` : 'difference',
        overlay,
        'no comparison',
      ],
    ] as const;
    for (const [label, image, empty] of s.status === 'pass' && !compare ? [all[1]] : all) {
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
    const sections = catalogue(shown, data.sections);
    const cards = new Map(await Promise.all(shown.map(async (x) => [x.name, await story(d!, x, mine)] as const)));
    if (mine !== generation) return;
    const main = $('stories');
    const index = $('index');
    main.replaceChildren();
    index.replaceChildren();
    if (shown.length === 0 && (data.running || onlyChanged)) {
      main.append(el(doc, 'p', { class: 'none' }, data.running ? 'rendering...' : 'No story differs from its golden.'));
    }
    for (const sec of sections) {
      const title = sec.id.charAt(0).toUpperCase() + sec.id.slice(1);
      const foundation = sec.id === 'foundation';
      const link = el(doc, 'a', { href: `#sec-${sec.id}` }, title);
      const entry = el(doc, 'div', { class: 'sec' });
      entry.append(link);
      const section = el(doc, 'section', { id: `sec-${sec.id}` });
      section.append(el(doc, 'h2', {}, title));
      if (sec.groups.length === 0 && !foundation)
        section.append(
          el(
            doc,
            'p',
            { class: 'none' },
            sec.id === 'scenarios' ? 'user flows arrive with the demo fixtures' : 'no stories yet',
          ),
        );
      if (foundation) {
        // the glyph sheets, one per category, under Glyphs; the text specimens follow as their own subsection
        for (const sheet of data.glyphSheets ?? []) {
          const gid = `cmp-foundation-glyphs-${sheet.group}`;
          const group = el(doc, 'div', { class: 'component', id: gid });
          group.append(el(doc, 'h3', {}, `Glyphs: ${sheet.group}`));
          entry.append(el(doc, 'a', { href: `#${gid}`, class: 'cmp' }, `glyphs: ${sheet.group}`));
          const card = el(doc, 'article', { class: 'story' });
          card.append(
            el(doc, 'p', { class: 'desc' }, sheet.glyphs.map((g) => `${g.id.split('/')[1]} (${g.kind})`).join(', ')),
          );
          const img = el(doc, 'img', { src: host.glyphSheetUrl(sheet.group), alt: `the ${sheet.group} glyphs` });
          card.append(img);
          group.append(card);
          section.append(group);
        }
      }
      const lone = sec.groups.length === 1 && sec.groups[0]!.component === sec.id;
      for (const g of sec.groups) {
        const gid = `cmp-${sec.id}-${g.component}`;
        const group = el(doc, 'div', { class: 'component', id: gid });
        if (!lone) {
          group.append(el(doc, 'h3', {}, g.component));
          entry.append(el(doc, 'a', { href: `#${gid}`, class: 'cmp' }, g.component));
        }
        for (const x of g.first) group.append(cards.get(x.name)!);
        if (g.edge.length > 0) {
          const fold = el(doc, 'details', { class: 'edge' });
          fold.append(el(doc, 'summary', {}, `Edge cases (${g.edge.length})`));
          for (const x of g.edge) fold.append(cards.get(x.name)!);
          group.append(fold);
        }
        section.append(group);
      }
      index.append(entry);
      main.append(section);
    }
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
