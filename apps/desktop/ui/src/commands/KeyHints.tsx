// The shortcut hints: one fixed layer over the page that draws a key cap under every visible control marked `data-shortcut` (the command it
// runs) or `data-shortcut-host` (the commands its menu holds). It only reads the controls' boxes; the controls carry nothing but the
// attribute, so showing the hints moves nothing. Which commands show comes from the held modifiers (key-hints.ts).
import { For, Show, createEffect, createMemo, createSignal, onCleanup, type Accessor } from 'solid-js';
import { formatShortcut } from '@digi/workbench-core/ui/menu/format-shortcut.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import KeyCap from '@digi/workbench-core/ui/components/KeyCap.tsx';
import { hintFor, idsOf, placeCaps, type CapBox, type HeldModifiers } from './key-hints';
import './key-hints.css';

interface Target {
  /** Stable per element, so a re-measure keeps the cap's measured width. */
  key: number;
  keys: string;
  centerX: number;
  bottom: number;
}

const visible = (el: Element) => {
  if (!el.isConnected) return false;
  const r = el.getBoundingClientRect();
  if (r.width === 0 || r.height === 0) return false;
  if (r.bottom < 0 || r.right < 0 || r.top > innerHeight || r.left > innerWidth) return false;
  const style = getComputedStyle(el);
  return style.display !== 'none' && style.visibility !== 'hidden';
};

export default function KeyHints(props: { held: Accessor<HeldModifiers | undefined>; platform: Platform }) {
  const [targets, setTargets] = createSignal<Target[]>([]);
  const [sizes, setSizes] = createSignal<Record<number, { width: number; height: number }>>({});
  const [viewport, setViewport] = createSignal({ width: innerWidth, height: innerHeight });
  const ids = new WeakMap<Element, number>();
  let nextId = 0;

  const measure = (held: HeldModifiers) => {
    const found: Target[] = [];
    for (const el of document.querySelectorAll<HTMLElement>('[data-shortcut],[data-shortcut-host]')) {
      if (!visible(el)) continue;
      const hint = hintFor(idsOf(el), held, props.platform);
      if (!hint) continue;
      const r = el.getBoundingClientRect();
      if (!ids.has(el)) ids.set(el, nextId++);
      found.push({
        key: ids.get(el) as number,
        keys: formatShortcut(hint.accelerator, props.platform),
        centerX: r.left + r.width / 2,
        bottom: r.bottom,
      });
    }
    setViewport({ width: innerWidth, height: innerHeight });
    setTargets(found);
  };

  createEffect(() => {
    const held = props.held();
    if (!held) {
      setTargets([]);
      return;
    }
    measure(held);
    const again = () => measure(held);
    window.addEventListener('resize', again);
    // measured in the next frame: a change of layout inside an observer callback would loop
    let frame = 0;
    const watch = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(again);
    });
    watch.observe(document.body);
    onCleanup(() => {
      window.removeEventListener('resize', again);
      watch.disconnect();
      cancelAnimationFrame(frame);
    });
  });

  // a cap is hidden until its own size is known, then placed with the others
  const sizeWatch = new ResizeObserver((entries) => {
    const read = entries.map((entry) => {
      const { width, height } = entry.target.getBoundingClientRect();
      return [Number((entry.target as HTMLElement).dataset.hintKey), { width, height }] as const;
    });
    // set in the next frame: the placement changes styles, which must not happen inside the observer callback
    requestAnimationFrame(() => setSizes((now) => ({ ...now, ...Object.fromEntries(read) })));
  });
  onCleanup(() => sizeWatch.disconnect());

  const placed = createMemo(() => {
    // a cap is placed once its own size is known: the targets without one wait for the next measure
    const sized = targets().flatMap((t) => {
      const size = sizes()[t.key];
      return size ? [{ key: t.key, box: { ...t, ...size } satisfies CapBox }] : [];
    });
    const spots = placeCaps(
      sized.map((s) => s.box),
      viewport(),
    );
    return new Map(sized.flatMap((s, i) => (spots[i] ? [[s.key, spots[i]] as const] : [])));
  });

  return (
    <div class="key-hints" aria-hidden="true">
      <Show when={props.held()}>
        <For each={targets()}>
          {(target) => (
            <div
              class="key-hint"
              data-testid="key-hint"
              data-hint-key={target.key}
              ref={(el) => sizeWatch.observe(el)}
              style={{
                left: `${placed().get(target.key)?.left ?? 0}px`,
                top: `${placed().get(target.key)?.top ?? 0}px`,
                visibility: placed().has(target.key) ? 'visible' : 'hidden',
              }}
            >
              <KeyCap keys={target.keys} />
            </div>
          )}
        </For>
      </Show>
    </div>
  );
}
