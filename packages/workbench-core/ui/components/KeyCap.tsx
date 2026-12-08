// A shortcut as key caps. It takes the text `formatShortcut` made: "⌘0" or "⇧⌘S" on macOS (one cap per modifier), "Ctrl+Shift+S" elsewhere.
import { For } from 'solid-js';
import './key-cap.css';

const MAC_MODIFIERS = /^([⌃⌥⇧⌘]*)(.*)$/u;

/** The caps of a formatted shortcut, in order. */
export function keyCaps(formatted: string): string[] {
  if (formatted.includes('+') && formatted.length > 1) return formatted.split('+');
  const [, modifiers, key] = MAC_MODIFIERS.exec(formatted) ?? [];
  return [...(modifiers ?? ''), ...(key ? [key] : [])];
}

export default function KeyCap(props: { keys: string }) {
  return (
    <span class="keycaps" aria-label={props.keys}>
      <For each={keyCaps(props.keys)}>{(cap) => <kbd class="keycap">{cap}</kbd>}</For>
    </span>
  );
}
