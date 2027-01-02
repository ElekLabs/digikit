// The module map of the UI layers (docs/DESIGN-SYSTEM.md "Layers"). check.mjs writes a Clang module map from this table and has Clang check every include of every file in it.
// A file is in the first entry that matches it. An entry may include the files of the entries it `uses`; nothing else.

import { readFileSync } from 'node:fs';

const UI = 'sdk/include/dk/ui';
const PACKAGE = 'runtime/apps/ui-components';

/** Where `#include <...>` is searched. */
export const INCLUDE_DIRS = ['sdk/include', 'runtime/core/include'];

/** Every header here is in the map: one that no entry names is in `system`. */
export const HEADER_ROOT = 'sdk/include/dk';

/** The folders of the code that has screens (screen-dirs.txt). A `*_screen.c` or `*_screen.h` there is a file of the `screen` layer. */
export const SCREEN_DIRS = readFileSync(new URL('screen-dirs.txt', import.meta.url), 'utf8')
  .split('\n')
  .filter((line) => line && !line.startsWith('#'));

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
    name: 'keynames',
    // which keys there are and what each is called: text a component may draw (key caps). No events, no handling.
    files: ['sdk/include/dk/shared/{keys,key_labels}.h', 'sdk/include/dk/core/key_names.h'],
    uses: [],
    instead: 'keep this header to key numbers and names',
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
      'sdk/include/dk/sample/gen/sample.h', // gen/imports.h calls the sample service, so it is in `system`
      'sdk/include/dk/shared/handles.h',
      // the size check of a style struct, shared by the package's drawing sources and the SDK's
      'sdk/src/ui/style_load.h',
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
    files: [
      `${UI}/components/**`,
      `${UI}/ui.h`,
      `${PACKAGE}/src/**`,
      'sdk/src/ui/{browser_view,page_dots,page_row,param_page,scroll_page}.{c,h}',
    ],
    uses: [...DRAWING, 'layout', 'widgets', 'keynames'],
    instead:
      'a component handles no keys: take the state as a view struct and leave keys and focus to the controls layer',
  },
  {
    name: 'keys',
    files: ['sdk/include/dk/platform/input_event.h', 'sdk/include/dk/input/**'],
    uses: ['values', 'keynames'],
    instead: 'keep this header to key names and events',
  },
  {
    name: 'controls',
    // keys and focus; the SDK's focus draws and chooser view join them to the components
    files: [`${UI}/controls/**`, `${UI}/gen/focus_consts.h`, 'sdk/src/ui/focus/**', 'sdk/src/chooser/view.c'],
    uses: [...DRAWING, 'layout', 'widgets', 'components', 'keys', 'keynames', 'system'],
    instead: 'move the shared part down into a component or a widget',
  },
  {
    name: 'types',
    // the package's own plain types and text helpers that a screen of the menu may use: each is named here
    files: ['runtime/apps/digikit-menu/src/{dkm_row,dkm_wrap}.h'],
    uses: DRAWING,
    instead: 'keep this header to plain types and text helpers',
  },
  {
    name: 'screen',
    uses: [...DRAWING, 'layout', 'widgets', 'components', 'types'],
    instead:
      'a screen file includes only the drawing layers and other *_screen.h files: put everything else it shows, texts included, in its view struct, and let the view fill it',
  },
  // the firmware services: the view pool, dialogs, settings, the stock tier and the generated imports. Its includes are not checked.
  { name: 'system', unchecked: true, uses: [] },
];

/** A known break, as `{ file, include, why }`: `why` is the reason it stands and what removes it. */
export const EXCEPTIONS = [];
