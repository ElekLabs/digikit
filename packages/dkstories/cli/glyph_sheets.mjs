// The Glyphs section of the catalogue, generated from the glyph set (not stories): one contact sheet per category, drawn by the glyph tool's own export (packages/dkglyph sheetPng),
// so there is one implementation of the picture. A static glyph shows once, a states glyph in each state, a value glyph at its first, middle and last frame.
import path from 'node:path';
import { loadDesign, loadSet, nodeSource, sheetPng } from '../../dkglyph/src/index.ts';

/** The font glyphs are specimens of the Text section, not icons. */
const FONT_GROUP = 'fonts';
/** Frames shown of a value glyph: its minimum, middle and maximum. */
const VALUE_FRAMES = 3;

/**
 * The sheets of the default set of the design root: [{group, glyphs: [{id, kind}], png}], by category in the order of the set.
 * @param {string} designRoot the design root (sdk/design)
 */
export async function glyphSheets(designRoot) {
  const design = loadDesign(path.resolve(designRoot), nodeSource);
  const set = await loadSet(design, design.defaultSet);
  const groups = [...new Set(set.glyphs.filter((g) => g.rendered).map((g) => g.group))].filter((g) => g !== FONT_GROUP);
  return groups.map((group) => ({
    group,
    glyphs: set.glyphs.filter((g) => g.rendered && g.group === group).map((g) => ({ id: g.id, kind: g.rendered.kind })),
    png: sheetPng(set, { group, shown: VALUE_FRAMES }),
  }));
}
