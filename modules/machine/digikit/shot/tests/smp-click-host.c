/* Host test of the SMP click of src/module.c: the list opens on the value the page shows, a pick is set as a turn of the knob on the clicked track, and a refusal
   shows on the page. The runtime's part (which value the page shows, what a turn writes, when it is refused) is tested in the runtime and machines crates. */
#include <assert.h>
#include <string.h>
#include "../src/module.c"

uint32_t
    dk_stub_columns[DK_STUB_TUNE_FRAMES * 17]; /* the stub glyphs' pixels: nothing draws here */
static int32_t opened, turn_status, turns, turned_value;
static uint32_t turned_track;
static dk_param_id turned;
static dk_sample_picker_pick_fn *pick;
static const char *toast;

void dk_sample_picker_open_pool(int32_t current, dk_sample_picker_pick_fn *fn, void *arg)
{
    (void)arg;
    opened = current;
    pick = fn;
}

int32_t dk_param_find(const char *module, const char *id, dk_param_id *out)
{
    assert(!strcmp(module, "digikit/shot") && !strcmp(id, "smp"));
    *out = (dk_param_id){.module = 7, .item = 9};
    return DK_OK;
}

int32_t dk_param_turn(dk_param_id p, uint32_t track, int32_t value)
{
    turned = p;
    turned_track = track;
    turned_value = value;
    turns++;
    return turn_status;
}

int32_t dk_ui_toast(dk_ui *ui, const char *text)
{
    (void)ui;
    toast = text;
    return DK_OK;
}

/* what init, fini and the pages of the module call: no part of the click */
void shot_range_init(void)
{
}
void shot_controls_draw(const dk_canvas *c, const dk_page_state *f)
{
    (void)c;
    (void)f;
}
void shot_range_draw(const dk_canvas *c, const dk_page_state *f)
{
    (void)c;
    (void)f;
}
void shot_range_input(const dk_input_event *e, const dk_page_state *s)
{
    (void)e;
    (void)s;
}
void sample_view_init(sample_view *v, dk_sample_pool *p)
{
    (void)v;
    (void)p;
}
int32_t dk_sample_pool_open(dk_module_ctx *c, dk_sample_pool **out)
{
    (void)c;
    (void)out;
    return DK_E_MISSING;
}
int32_t dk_settings_open(dk_module_ctx *c, dk_settings **out)
{
    (void)c;
    (void)out;
    return DK_E_MISSING;
}
int32_t dk_files_open(dk_module_ctx *c, dk_files **out)
{
    (void)c;
    (void)out;
    return DK_E_MISSING;
}
int32_t dk_ui_open(dk_module_ctx *c, dk_ui **out)
{
    (void)c;
    (void)out;
    return DK_E_MISSING;
}
int32_t dk_sample_picker_init(dk_sample_pool *p, dk_files *f, dk_ui *u, dk_settings *s)
{
    (void)p;
    (void)f;
    (void)u;
    (void)s;
    return DK_OK;
}
void dk_sample_picker_fini(void)
{
}

int main(void)
{
    const dk_parameter_def *smp = &dk_module_parameters[AT_SMP];
    assert(!strcmp(smp->id, "smp") && smp->on_click);

    /* the value the page shows (the track's, or a lock's while its step key is held) is the entry the list opens on; below 0 marks none */
    smp->on_click(0, 3, 5 << 8);
    assert(opened == 5);
    smp->on_click(0, 3, (9 << 8) | 0x40);
    assert(opened == 9);
    smp->on_click(0, 2, -0x100);
    assert(opened == -1);

    /* the pick is a turn of SMP on the clicked track */
    turn_status = DK_OK;
    pick(0, 11);
    assert(turns == 1 && turned.module == 7 && turned.item == 9);
    assert(turned_track == 2 && turned_value == 11 << 8 && !toast);

    turn_status = DK_E_HELD;
    pick(0, 4);
    assert(!strcmp(toast, "RELEASE KEY TO SET SMP"));
    turn_status = DK_E_NOT_FOUND;
    pick(0, 4);
    assert(!strcmp(toast, "SMP NOT SET"));
    return 0;
}
