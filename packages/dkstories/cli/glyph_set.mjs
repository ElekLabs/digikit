// The Glyphs section of the catalogue, generated from the glyph set (not stories): the set as the glyph tool's own export has it (packages/dkglyph setJson: kind, size, frames),
// which the preview draws and animates itself, so there is one source of the pictures.
import path from 'node:path';
import { loadDesign, loadSet, nodeSource, setJson } from '../../dkglyph/src/index.ts';

/** The font glyphs are specimens of the Text section, not icons. */
const FONT_GROUP = 'fonts';

/**
 * The glyphs of the default set of the design root, without the font glyphs, in the order of the set (the preview groups them by category).
 * @param {string} designRoot the design root (sdk/design)
 */
export async function glyphSet(designRoot) {
  const design = loadDesign(path.resolve(designRoot), nodeSource);
  const set = await loadSet(design, design.defaultSet);
  return setJson(set).glyphs.filter((g) => g.group !== FONT_GROUP);
}
