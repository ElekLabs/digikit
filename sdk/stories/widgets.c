/* Stories of <dk/page/widgets.h>: encoder, level, tune and sample. */
#include <dk/page/widgets.h>
#include "stories.h"

static void encoder_min(const dk_canvas *c)
{
    dk_page_encoder(c, 40, 18, 0);
}
static void encoder_mid(const dk_canvas *c)
{
    dk_page_encoder(c, 40, 18, 64);
}
static void encoder_max(const dk_canvas *c)
{
    dk_page_encoder(c, 40, 18, 127);
}
static void level_min(const dk_canvas *c)
{
    dk_page_level(c, 45, 18, 0);
}
static void level_mid(const dk_canvas *c)
{
    dk_page_level(c, 45, 18, 64);
}
static void level_max(const dk_canvas *c)
{
    dk_page_level(c, 45, 18, 127);
}
static void tune_zero(const dk_canvas *c)
{
    dk_page_tune(c, 38, 18, 0);
}
static void tune_fraction(const dk_canvas *c)
{
    dk_page_tune(c, 38, 18, 20);
}
static void tune_negative(const dk_canvas *c)
{
    dk_page_tune(c, 38, 18, -56);
}
static void sample_empty(const dk_canvas *c)
{
    dk_page_sample(c, 38, 18, 0, DK_WIDGET_SAMPLE_EMPTY);
}
static void sample_ready(const dk_canvas *c)
{
    dk_page_sample(c, 38, 18, 42, DK_WIDGET_SAMPLE_READY);
}
static void sample_loading(const dk_canvas *c)
{
    dk_page_sample(c, 38, 18, 0, DK_WIDGET_SAMPLE_LOADING);
}
static void sample_missing(const dk_canvas *c)
{
    dk_page_sample(c, 38, 18, 0, DK_WIDGET_SAMPLE_MISSING);
}

static const dk_story stories[] = {
    {"widgets-encoder-min", encoder_min, 0},
    {"widgets-encoder-mid", encoder_mid, "encoder"},
    {"widgets-encoder-max", encoder_max, 0},
    {"widgets-level-min", level_min, 0},
    {"widgets-level-mid", level_mid, "level"},
    {"widgets-level-max", level_max, 0},
    {"widgets-tune-zero", tune_zero, 0},
    {"widgets-tune-fraction", tune_fraction, "tune"},
    {"widgets-tune-negative", tune_negative, 0},
    {"widgets-sample-empty", sample_empty, 0},
    {"widgets-sample-ready", sample_ready, "sample"},
    {"widgets-sample-loading", sample_loading, 0},
    {"widgets-sample-missing", sample_missing, 0},
};

const dk_story *dk_stories_widgets(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
