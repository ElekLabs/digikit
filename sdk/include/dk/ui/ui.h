/**
 * @file dk/ui/ui.h
 * This header includes all drawing headers of the design system: the metrics, the widgets, the components and the layout functions.
 *
 * Use it when your module draws its own screen. When you need only one part, include its header. The menus and dialogs of the stock firmware are not here: see <dk/platform/ui.h>.
 */
#ifndef DK_UI_H
#define DK_UI_H
/* For maintainers: the tiers are those of docs/design/design-system.md. The stock tier is the imports of core/ui; a module asks for them on purpose. */
#include <dk/ui/metrics/font_metrics.h>
#include <dk/ui/metrics/font_boxes.h>
#include <dk/ui/metrics/browser_list.h>
#include <dk/ui/metrics/check_list.h>
#include <dk/ui/metrics/detail_list.h>
#include <dk/ui/metrics/empty_page.h>
#include <dk/ui/metrics/key_caps.h>
#include <dk/ui/metrics/list.h>
#include <dk/ui/metrics/page_dots.h>
#include <dk/ui/metrics/slot.h>
#include <dk/ui/metrics/value_bar.h>
#include <dk/ui/metrics/peaks.h>
#include <dk/ui/metrics/playhead.h>
#include <dk/ui/metrics/range_markers.h>
#include <dk/ui/metrics/waveform.h>
#include <dk/ui/metrics/zoom.h>
#include <dk/ui/metrics/knob_grid.h>
#include <dk/ui/metrics/route.h>
#include <dk/ui/metrics/scrollbar.h>
#include <dk/ui/metrics/scroll_text.h>
#include <dk/ui/metrics/search_bar.h>
#include <dk/ui/metrics/settings_pane.h>
#include <dk/ui/metrics/side_panel.h>
#include <dk/ui/metrics/strips.h>
#include <dk/ui/metrics/track_grid.h>
#include <dk/ui/widgets/choice_icon.h>
#include <dk/ui/widgets/encoder.h>
#include <dk/ui/widgets/indicator.h>
#include <dk/ui/widgets/level.h>
#include <dk/ui/widgets/peaks.h>
#include <dk/ui/widgets/playhead.h>
#include <dk/ui/widgets/range_markers.h>
#include <dk/ui/widgets/dotted_frame.h>
#include <dk/ui/widgets/slot.h>
#include <dk/ui/widgets/track_cell.h>
#include <dk/ui/widgets/trig_hint.h>
#include <dk/ui/widgets/tune.h>
#include <dk/ui/widgets/value_glyph.h>
#include <dk/ui/widgets/zoom.h>
#include <dk/ui/components/browser_list.h>
#include <dk/ui/components/check_list.h>
#include <dk/ui/components/column_row.h>
#include <dk/ui/components/detail_list.h>
#include <dk/ui/components/detail_row.h>
#include <dk/ui/components/empty_page.h>
#include <dk/ui/components/hint_strip.h>
#include <dk/ui/components/key_caps.h>
#include <dk/ui/components/page_dots.h>
#include <dk/ui/components/param_page.h>
#include <dk/ui/components/param_row.h>
#include <dk/ui/components/route.h>
#include <dk/ui/components/scrollbar.h>
#include <dk/ui/components/scroll_text.h>
#include <dk/ui/components/search_bar.h>
#include <dk/ui/components/selection_block.h>
#include <dk/ui/components/selection_row.h>
#include <dk/ui/components/settings_pane.h>
#include <dk/ui/components/side_panel.h>
#include <dk/ui/components/waveform.h>
#include <dk/ui/components/title_bar.h>
#include <dk/ui/components/track_grid.h>
#include <dk/ui/components/value_bar.h>
#include <dk/ui/layout/align.h>
#include <dk/ui/layout/inset.h>
#include <dk/ui/layout/grid.h>
#include <dk/ui/layout/knob_grid.h>
#include <dk/ui/layout/browser_window.h>
#include <dk/ui/layout/list_area.h>
#include <dk/ui/layout/list_rows.h>
#include <dk/ui/layout/row_columns.h>
#include <dk/ui/layout/split.h>
#include <dk/ui/layout/strips.h>
#include <dk/ui/layout/text_fit.h>
#endif
