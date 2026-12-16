/** Lay a module folder over a design tree held in memory: one glyph that imports a helper, and one whose helper imports through another helper. */
export function overlayFiles(files: Map<string, Uint8Array>): void {
  const text = (t: string) => new TextEncoder().encode(t);
  files.set(
    '/mod/glyphs/own/dot.glyph.mjs',
    text(
      "import { x } from './pos.mjs'; export default { title: 'Dot', size: 'knob', draw(p) { p.rect(x, 3, 2, 2); } };",
    ),
  );
  files.set('/mod/glyphs/own/pos.mjs', text('export const x = 4;'));
  // a helper whose own source holds quotes, imported through another helper: its data URL sits in a quoted specifier
  files.set(
    '/mod/glyphs/own/quoted.glyph.mjs',
    text(
      "import font from './font.mjs'; export default { title: 'Quoted', size: 'knob', draw(p) { p.rect(font.rows.length, 3, 2, 2); } };",
    ),
  );
  files.set('/mod/glyphs/own/font.mjs', text("export default { rows: ['#.#', \"'#'\"] };"));
}
