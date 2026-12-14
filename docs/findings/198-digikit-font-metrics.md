# 198: Stock font metrics of the three devices

Question: do the stock UI font and the large ROM font have the same metrics on the Digitakt II, Digitone II and Syntakt, so that one width table serves the digikit font and `dk_ui_px_of`?

Method: read the FontData headers (finding 155 section 5) from the `out/sections/<image>/section_3_MAIN_OS.bin` of DT2 1.17 (base 0x40000400), DN2 1.12 and ST 1.42, and the 256-byte width table each header points to. Only numbers were read: no glyph pixels are copied or stored anywhere in the repository (the digikit letter shapes are our own drawing).

- **[D]** Stock UI font: DT2 0x402a9be0, DN2 0x40294710; header words 0, 3, 1 (bearing), 6 (box height); `ST` has a header with the same words and a width table with the same bytes, found by content in its MAIN OS. Glyph widths for 0x20 to 0x7e: `21355331223323133333333333123333533333333333333333333333333232332333332331231333333323333333134` (one digit per character; letters and digits 3, space 2, `!` `'` `.` `:` `|` `i` `l` 1, `#` `$` `@` 5, `~` 4).
- **[D]** Large ROM font: DT2 0x402a764c, DN2 0x4029217c; header words 0, 7, 2, 15 (box height); the width table is the same on ST. Widths: `52577773335634257377777777234447877776677257677777776777776353573777775772773777777757777764247`. The font draws A to Z, 0 to 9, space and `~!@#$%^&()_+-=`; the table has an entry for every character.
- **[D]** DT2 and DN2 tables are byte-identical (checked on the width bytes and the header). Spacing between characters is 1 (the width routine adds the glyph widths and one between neighbours, finding 155).
- **[C]** The hand-kept `dk_ui_px_of` took 4 for every character except space (3), `.` (2) and `~` (5): right for letters, digits, space, `.` and `~`, but `!` `'` `:` `;` `,` `|` `i` `l` and the brackets are narrower, `#` `$` `@` wider. It now reads the measured table (`sdk/include/dk/design/font_metrics.h`, generated from `sdk/design/sets/digikit/fonts/metrics.mjs`); the pixel counts of those characters in menu padding change by the difference.
- **[O]** The width table was read on ST by content, not through its own header pointer; a second agent has not checked these against image bytes.
