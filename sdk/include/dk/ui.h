/* <dk/ui.h>: the design system's drawing tiers in one include: the measurements (ui/metrics), the widgets that show one value from a glyph (ui/widgets), the drawn components
   (ui/components) and the layout functions (ui/layout), the tiers of docs/design/design-system.md. Include the single header when only one is needed. The stock tier (ui/stock:
   the menus and dialogs the firmware draws) is not in it: those calls are imports of core/ui (<dk/platform/ui.h>) and a module asks for them on purpose. */
#ifndef DK_UI_H
#define DK_UI_H
#include <dk/ui/metrics/font_metrics.h>
#include <dk/ui/metrics/font_boxes.h>
#include <dk/ui/metrics/check_list.h>
#include <dk/ui/metrics/list.h>
#include <dk/ui/metrics/page_dots.h>
#include <dk/ui/metrics/slot.h>
#include <dk/ui/metrics/value_bar.h>
#include <dk/ui/metrics/waveform.h>
#include <dk/ui/metrics/zoom.h>
#include <dk/ui/metrics/knob_grid.h>
#include <dk/ui/metrics/scrollbar.h>
#include <dk/ui/metrics/search_bar.h>
#include <dk/ui/metrics/side_panel.h>
#include <dk/ui/metrics/strips.h>
#include <dk/ui/widgets/choice_icon.h>
#include <dk/ui/widgets/encoder.h>
#include <dk/ui/widgets/indicator.h>
#include <dk/ui/widgets/level.h>
#include <dk/ui/widgets/slot.h>
#include <dk/ui/widgets/tune.h>
#include <dk/ui/widgets/value_glyph.h>
#include <dk/ui/widgets/zoom.h>
#include <dk/ui/components/check_list.h>
#include <dk/ui/components/hint_strip.h>
#include <dk/ui/components/page_dots.h>
#include <dk/ui/components/param_row.h>
#include <dk/ui/components/scrollbar.h>
#include <dk/ui/components/search_bar.h>
#include <dk/ui/components/selection_row.h>
#include <dk/ui/components/side_panel.h>
#include <dk/ui/components/waveform.h>
#include <dk/ui/components/title_bar.h>
#include <dk/ui/components/value_bar.h>
#include <dk/ui/layout/align.h>
#include <dk/ui/layout/inset.h>
#include <dk/ui/layout/knob_grid.h>
#include <dk/ui/layout/list_area.h>
#include <dk/ui/layout/list_rows.h>
#include <dk/ui/layout/split.h>
#include <dk/ui/layout/strips.h>
#include <dk/ui/layout/text_fit.h>
#endif
