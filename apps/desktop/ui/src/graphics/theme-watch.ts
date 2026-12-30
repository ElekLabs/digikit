// A canvas paints colours that it read from the theme: it has to hear when the theme or the palette changes.

/** Calls `changed` after each change; returns what stops that. */
export function watchTheme(changed: () => void): () => void {
  const observer = new MutationObserver(changed);
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'data-palette'] });
  return () => observer.disconnect();
}
