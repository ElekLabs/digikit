// The stock text metrics of the digikit font: facts measured from the ROM font headers of the current firmware image of each device
// (the width tables of two devices were measured identical and the third matched by content [O], so the metrics are one table for every device and need no devices/*.toml entry; docs/findings/206-digikit-font-metrics.md).
// Only numbers live here: the letter shapes are our own drawing (small-shapes.mjs).
//
// `widths` is the pixel width of each glyph, one digit per character from 0x20 to 0x7e. The advance of a character is its width plus
// `spacing`; the text routine of the firmware gives a string the sum of its widths plus one `spacing` between neighbours, no trailing one.
// `height` is the rows of the glyph box (the `y` of a canvas text call is its top row). `bearing` is the rows the firmware draws the glyphs below that box: its text call takes the baseline and draws from `bearing` rows under it (finding 203 section 1),
// so a text at `y` has its glyph rows at y + bearing .. y + bearing + height - 1 (the box's own first rows stay blank, the last rows fall below the box).
export const FIRST = 0x20;
export const LAST = 0x7e;

export const small = {
  height: 6,
  bearing: 1,
  spacing: 1,
  widths: '21355331223323133333333333123333533333333333333333333333333232332333332331231333333323333333134',
};

export const large = {
  height: 15,
  bearing: 2,
  spacing: 1,
  // the large ROM font draws A to Z, 0 to 9, space and ~!@#$%^&()_+-=; the table has an entry for every character.
  widths: '52577773335634257377777777234447877776677257677777776777776353573777775772773777777757777764247',
};

/** The width of the character with code `code` in `font`. */
export const widthOf = (font, code) => Number(font.widths[code - FIRST]);
