/* core/ui-components: the waveform of a sample with its markers (<dk/ui/components/waveform.h>), composed of the peaks, the range markers and the playhead. Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include "ui_components.h"
#include <dk/ui/components/waveform.h>

void dk_waveform_draw(const dk_canvas *c, const dk_waveform_view *given,
                      const dk_waveform_style *style)
{
    dk_waveform_view own = dk_waveform_view_make();
    const dk_waveform_view *view = &own;
    dk_waveform_style stock;
    dk_peaks_view peaks = dk_peaks_view_make();
    dk_range_markers_view markers = dk_range_markers_view_make();
    if (!c || !given || !c->fill_rect)
        return;
    if (!dk_ui_style_load(&own, sizeof own, given, DK_WAVEFORM_VIEW_SIZE_V1, "waveform_view"))
        return;
    stock = dk_waveform_style_stock();
    if (style &&
        !dk_ui_style_load(&stock, sizeof stock, style, DK_WAVEFORM_STYLE_SIZE_V1, "waveform_style"))
        return;
    style = &stock;
    if (c->width < 2 || c->height < 8)
        return;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    peaks.frames = view->frames;
    peaks.window = view->window;
    if (view->status == DK_WAVEFORM_READY || view->status == DK_WAVEFORM_NO_DETAIL) {
        peaks.overview = view->overview;
        peaks.bins = view->bins;
        peaks.exact = view->exact;
        peaks.exact_cols = view->exact_cols;
        peaks.held = view->held;
        peaks.held_first = view->held_first;
        peaks.held_span = view->held_span;
        peaks.held_cols = view->held_cols;
    }
    if (view->fade && view->fade->look >= 3)
        peaks.fade = view->fade;
    dk_peaks_draw(c, &peaks, style->peaks);
    if (view->status == DK_WAVEFORM_NO_DETAIL && c->text && c->text_width) {
        /* the status band: the columns of the text and its pad, cleared over the full height, so no sliver of a peak is left above, below or beside the text */
        int32_t pad = style->status_pad, tw = c->text_width(c, "NO DETAIL");
        int32_t x0 = ((int32_t)c->width - tw) / 2 - pad;
        c->fill_rect(c, x0, 0, x0 + tw + 2 * pad - 1, (int32_t)c->height - 1, 0);
    }
    dk_crossfade_view fade;
    if (view->fade) {
        fade = *view->fade;
        fade.window = view->window;
        dk_crossfade_draw(c, &fade);
    }
    markers.window = view->window;
    markers.start_frame = view->start_frame;
    markers.end_frame = view->end_frame;
    markers.active = view->active;
    dk_range_markers_draw(c, &markers, style->markers);
    if (view->fade)
        dk_crossfade_rail_draw(c, &fade);
    if (view->playhead)
        dk_playhead_draw(c, &view->window, *view->playhead, style->playhead);
    if (view->status == DK_WAVEFORM_NO_DETAIL && c->text && c->text_width) {
        static const char word[] = "NO DETAIL";
        int32_t tw = c->text_width(c, word), pad = style->status_pad;
        int32_t th = c->text_height_in ? c->text_height_in(c, DK_FONT_SMALL) : DK_FONT_SMALL_HEIGHT;
        int32_t x0 = ((int32_t)c->width - tw) / 2, y0 = ((int32_t)c->height - th) / 2;
        c->fill_rect(c, x0 - pad, y0 - pad, x0 + tw - 1 + pad, y0 + th - 1 + pad, 0);
        c->text(c, x0, y0, word);
    }
}
