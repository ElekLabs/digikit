import { buildCHarness } from '@digi/test-support/c-harness';
import { it } from 'vitest';
import { small } from '../design/sets/digikit/fonts/metrics.mjs';

/** What the wrap test reads of a font of metrics.mjs: a width digit per character and the pixels between neighbours. */
interface FontWidths {
  widths: string;
  spacing: number;
}
const smallFont = small as FontWidths;

// the C of the components that the system package serves to modules (runtime/apps/ui-components): the host tests compile the same files as the device
const paramComponents = [...['sub_canvas', 'param_row'].map((n) => `runtime/apps/ui-components/src/${n}.c`), 'sdk/src/ui/param_page.c'];
const subCanvas = 'runtime/apps/ui-components/src/sub_canvas.c';
// the drawings and rules of the sample widgets, which a module links into itself
const playMark = 'sdk/src/sample/ui/play_mark.c';
const frameWindow = ['sdk/src/sample/frame_window.c', 'sdk/src/sample/fraction.c'];
const waveformParts = [...frameWindow, ...['peaks', 'range_markers', 'playhead', 'waveform'].map((n) => `sdk/src/sample/ui/${n}.c`)];
// the list, bar and panel components of the same package (the draws a test of a page or of a component's contract calls)
const listComponents = ['sub_canvas', 'scrollbar', 'title_bar', 'column_row', 'side_panel', 'search_bar', 'scroll_text'].map((n) => `runtime/apps/ui-components/src/${n}.c`).concat('sdk/src/ui/page_dots.c');

function runHostC(source: string, ...extra: string[]) {
  buildCHarness({ sources: [source, ...extra], includes: ['sdk/include'] }).run({ timeoutMs: 10_000 });
}

it('lays out the DspHost v1 table as its header states', () => {
  runHostC('sdk/tests/host/dsp_host.c');
}, 40_000);

it('lays out the VoiceHost v1 table as its header states', () => {
  runHostC('sdk/tests/host/voice_host.c');
}, 40_000);

it('lays out the SampleStore v1 table as its header states', () => {
  runHostC('sdk/tests/host/sample_store.c');
}, 40_000);

it('draws the page widgets inside their bounds', () => {
  runHostC('sdk/tests/page/widgets.c', subCanvas, playMark);
}, 40_000);

it('draws the parameter row cell by cell, with the selection and the range of each draw', () => {
  runHostC('sdk/tests/page/param_row.c', ...paramComponents);
}, 40_000);

it('decides what the drawn components show at their limits', () => {
  runHostC('sdk/tests/page/components.c', ...listComponents);
}, 40_000);

it('lays out boxes by splitting, insetting, anchoring and the stock layouts, and draws inside them', () => {
  runHostC('sdk/tests/ui/layout.c', subCanvas);
}, 40_000);

it('draws the waveform and its marks inside the box', () => {
  runHostC('sdk/tests/ui/waveform.c', ...waveformParts);
}, 40_000);

it('scrolls a long text one character a step, pauses and turns at each end, and draws from its offset', () => {
  runHostC('sdk/tests/ui/scroll_text.c', ...listComponents);
}, 40_000);

it('splits a row into fixed and flex columns and draws their texts aligned, the flex one cut', () => {
  runHostC('sdk/tests/ui/column_row.c', ...listComponents);
}, 40_000);

it('wraps a text page so that its rows give back every character, measured with the digikit font', () => {
  buildCHarness({
    sources: ['sdk/tests/ui/scroll_page_wrap.c', ...listComponents, 'sdk/src/ui/page_row.c', 'sdk/src/ui/scroll_page.c'],
    includes: ['sdk/include', 'sdk/src/ui'],
    defines: [`SMALL_WIDTHS="${smallFont.widths}"`, `SMALL_SPACING=${smallFont.spacing}`],
  }).run({ timeoutMs: 10_000 });
}, 40_000);

it('zooms and scrolls the sample viewport, and says a refused call once for its cause', () => {
  runHostC('sdk/tests/sample/viewport.c', 'sdk/src/sample/fraction.c', 'sdk/src/sample/frame_of_word.c');
}, 40_000);

it('takes a proportion as the 64-bit product does', () => {
  runHostC('sdk/tests/sample/fraction.c', 'sdk/src/sample/fraction.c');
}, 40_000);

it('gives the loop and the fade of each case of the table', () => {
  runHostC('sdk/tests/sample/loop_piece.c', 'sdk/src/sample/loop_piece.c');
}, 40_000);

it('takes the loop and the fade in force as each case of the table says', () => {
  runHostC('sdk/tests/sample/loop_in_force.c');
}, 40_000);

it('takes the markers of a moved loop at the next pass as each case of the table says', () => {
  runHostC('sdk/tests/sample/loop_markers_in_force.c');
}, 40_000);

it('makes the INFO lines of a pool slot and of a file, cut to the buffer', () => {
  const dir = 'runtime/apps/ui-components/src';
  runHostC('sdk/tests/sample/info_lines.c', 'sdk/src/sample/slot_text.c', 'sdk/src/chooser/file_info.c', 'sdk/src/chooser/info_lines.c', 'sdk/src/core/text.c', `${dir}/text.c`, `${dir}/path.c`);
}, 40_000);

it('tells the module its result when the chooser view is gone, over a pool that closes late', () => {
  const dir = 'runtime/apps/ui-components/src';
  runHostC('sdk/tests/chooser/screen.c', 'sdk/src/chooser/chooser.c', 'sdk/src/chooser/screen.c', 'sdk/src/chooser/file_info.c', 'sdk/src/chooser/info_lines.c', 'sdk/src/sample/slot_text.c', 'sdk/src/chooser/row_sort.c', 'sdk/src/core/path.c', 'sdk/src/core/text.c', ...['text', 'path'].map((n) => `${dir}/${n}.c`));
}, 40_000);

it('reads and writes big-endian 32-bit fields', () => {
  runHostC('sdk/tests/core/bytes.c');
}, 40_000);

it('bounds every text helper to its buffer and formats numbers', () => {
  runHostC('sdk/tests/core/text.c', 'runtime/apps/ui-components/src/text.c', 'sdk/src/core/text.c');
}, 40_000);

it('joins, splits and names paths within the public limit', () => {
  runHostC('sdk/tests/core/path.c', 'runtime/apps/ui-components/src/path.c', 'sdk/src/core/path.c', 'runtime/apps/ui-components/src/text.c');
}, 40_000);

it('the native page callback reports H and level independently and rejects short frames', () => {
  // the fixture module's own C file is compiled in, with fakes for the builder imports
  buildCHarness({
    sources: ['sdk/tests/page/native-frame.c'],
    includes: ['.', 'sdk/include', 'tests/fixtures/modules/native-page/build/gen'],
  }).run({ timeoutMs: 10_000 });
}, 40_000);

it('picks the glyph frame for a value as the golden table says', () => {
  buildCHarness({ sources: ['sdk/tests/glyph/frame_at.c'], includes: ['sdk/include'] }).run({
    args: ['sdk/tests/glyph/frame-at.golden'],
    timeoutMs: 10_000,
  });
}, 40_000);

it('reads blocks of a 16-bit sample as a walk of one position does, at and away from the edges of a region', () => {
  runHostC('sdk/tests/sample/pcm16_reader.c');
}, 40_000);
