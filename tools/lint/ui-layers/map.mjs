// The module map of the UI layers (docs/DESIGN-SYSTEM.md "Layers"). check.mjs writes a Clang module map from this table and has Clang check every include of every file in it.
// A file is in the first entry that matches it. An entry may include the files of the entries it `uses`; nothing else.

const UI = 'sdk/include/dk/ui';
const PACKAGE = 'runtime/apps/ui-components';

/** Where `#include <...>` is searched. */
export const INCLUDE_DIRS = ['sdk/include', 'runtime/core/include'];

/** Every header here is in the map: one that no entry names is in `system`. */
export const HEADER_ROOT = 'sdk/include/dk';

/** The folders of the code that has screens: a `*_screen.c` or `*_screen.h` there is a screen, a `*_view.h` belongs to the system layer, and another header a screen includes is its data. */
export const SCREEN_DIRS = ['runtime/apps/digikit-menu/src', 'modules/*/*/*/src/c'];

const DRAWING = ['metrics', 'canvas', 'values'];

/** The layers, bottom first. `instead` is what to do when a file of the layer includes something it may not. */
export const LAYERS = [
  {
    name: 'metrics',
    files: [`${UI}/metrics/**`, `${UI}/gen/knob_box.h`],
    uses: [],
    instead: 'keep numbers only here',
  },
  {
    name: 'canvas',
    files: ['sdk/include/dk/platform/{canvas,sub_canvas}.h', 'sdk/include/dk/design/**'],
    uses: ['metrics'],
    instead: 'the canvas may use the measurements only',
  },
  {
    name: 'values',
    // plain types and text helpers with no screen and no key
    files: [
      'sdk/include/dk/core/{path,status,text,time}.h',
      'sdk/include/dk/chooser/{cell,logic}.h',
      'sdk/include/dk/page/gen/**',
      // sample/picker.h is no plain type: it opens files, settings and views, so it is in `system`
      'sdk/include/dk/sample/{frame_window,pool,view}.h',
      'sdk/include/dk/sample/gen/**',
      'sdk/include/dk/shared/handles.h',
    ],
    uses: ['metrics', 'canvas'],
    instead: 'keep this header to plain types and functions',
  },
  {
    name: 'layout',
    files: [`${UI}/layout/**`],
    uses: DRAWING,
    instead: 'move the shared part down into layout or metrics',
  },
  {
    name: 'widgets',
    files: [`${UI}/widgets/**`],
    uses: [...DRAWING, 'layout'],
    instead: 'move the shared part down into widgets, layout or metrics',
  },
  {
    name: 'components',
    // the drawing sources of the system package are the same layer as the component headers; dk/ui/ui.h includes every component
    files: [`${UI}/components/**`, `${UI}/ui.h`, `${PACKAGE}/src/**`],
    uses: [...DRAWING, 'layout', 'widgets'],
    instead:
      'a component handles no keys: take the state as a view struct and leave keys and focus to the controls layer',
  },
  {
    name: 'keys',
    files: ['sdk/include/dk/platform/input_event.h', 'sdk/include/dk/shared/keys.h', 'sdk/include/dk/input/**'],
    uses: ['values'],
    instead: 'keep this header to key names and events',
  },
  {
    name: 'controls',
    // keys and focus; the focus folder of the package joins them to the components
    files: [`${UI}/controls/**`, `${UI}/gen/focus_words.h`, `${PACKAGE}/focus/**`],
    uses: [...DRAWING, 'layout', 'widgets', 'components', 'keys', 'system'],
    instead: 'move the shared part down into a component or a widget',
  },
  {
    name: 'screens',
    uses: [...DRAWING, 'layout', 'widgets', 'components', 'data'],
    instead:
      'a screen file only draws: put keys, settings, files, focus and view calls in its *_view.c and pass what they give in the view struct',
  },
  {
    name: 'data',
    uses: DRAWING,
    instead: 'a header that a screen includes holds plain data and pure functions',
  },
  // the firmware services: the view pool, dialogs, settings, the stock tier and the generated imports. Its includes are not checked.
  { name: 'system', unchecked: true, uses: [] },
];

/** A known break: `file` includes `include`. `why` is the reason it stands and what removes it. */
export const EXCEPTIONS = [
  {
    file: 'sdk/include/dk/core/time.h',
    include: 'dk/core/module.h',
    why: 'dk_time_blocks is an import, and the generated import prototypes are only reached through core/module.h; it goes when patchkit gen writes the core imports as a header that includes nothing else',
  },
];
