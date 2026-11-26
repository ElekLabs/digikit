/* xfade.h: the internal header of the XFADE module. */
#ifndef XFADE_H
#define XFADE_H
#include <dk/core/module.h>
#include <dk/gen/machine.h>
#include <dk/platform/param.h>
#include <dk/sample/pool.h>
#include <dk/sample/view.h>
#include <dk/page/widgets.h>
#include <dk/platform/ui.h>
#include <dk/platform/dsp_link.h>
#include "xfade_params.h"
#include "sample_view.h"

extern sample_view xfade_samples; /* the pool view of both pages (module.c) */
extern dk_dsp_link
    *xfade_link; /* the DSP link of the page-2 playhead, 0 without core/dsp-link (module.c) */

void xfade_controls_draw(const dk_page_frame *f);
void xfade_range_draw(const dk_page_frame *f);
void xfade_range_event(const dk_page_event *event);

#endif
