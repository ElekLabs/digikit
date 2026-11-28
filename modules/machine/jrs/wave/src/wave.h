/* wave.h: the internal header of the WAVE module: what its C sources share. All of it is UI-task state. */
#ifndef WAVE_H
#define WAVE_H
#include <dk/core/module.h>
#include <dk/gen/machine.h>
#include <dk/page/widgets.h>
#include <dk/platform/dsp_link.h>
#include <dk/platform/files.h>
#include <dk/platform/param.h>
#include <dk/platform/samples.h>
#include <dk/platform/settings.h>
#include <dk/platform/ui.h>
#include <dk/sample/pool.h>
#include "wave_params.h"
#include "wt_conv.h"

/* The handles of init (module.c). ui, files, settings and link may be 0: the list, the browser, the tools, the saved values and the
   envelope (the page words need core/dsp-link) are then off. */
typedef struct wave_env {
    dk_sample_pool *pool;
    dk_ui *ui;
    dk_files *files;
    dk_settings *settings;
    dk_dsp_link *link;
} wave_env;
extern wave_env wave;

/* The table tools' values (page 2, knobs A, G and H), kept in the module's settings under "tools". */
typedef struct wave_tools {
    uint16_t seed;  /* GEN: 0 .. 9999 */
    uint8_t mode;   /* CONVERT: WT_CONV_* */
    uint8_t frames; /* log2 of the frame count - 3: 8, 16, 32, 64 */
} wave_tools;
extern wave_tools wave_tool;
#define WAVE_SEED_MAX 9999u
void wave_tools_load(void);
void wave_tools_turn(unsigned control, int32_t delta); /* control 0 SEED, 1 MODE, 2 FRMS */
static inline unsigned wave_tools_frames(void)
{
    return 8u << wave_tool.frames;
}
extern const char *const wave_mode_name[WT_CONV_MODES];

/* The pool entry of a pair's table: side 0 is A, 1 is B. */
static inline unsigned wave_slot(unsigned pair, unsigned side)
{
    return pair * 2u + side;
}

/* pages.c */
void wave_controls_draw(void *arg, const dk_page_frame *f);
void wave_table_draw(void *arg, const dk_page_frame *f);
void wave_table_event(void *arg, const dk_page_event *event);

#endif
