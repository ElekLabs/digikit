/* <dk/page/preset_list.h>: a scrolling list of presets that a click on a knob opens. Header only; hand-written.
   It is a DK_UI_WIDE menu (the firmware's scrolling list), not dk_ui_choice: the firmware's choice window keeps the positions of its rows in an array of
   8 words, so a title and more than 7 items write past the window's heap block.

     static const char *name(int32_t i) { return presets[i].name; }
     static void pick(int32_t i) { ... }
     static dk_preset_list list = DK_PRESET_LIST("MY PRESETS", PRESETS, name, pick);
     init:  dk_preset_list_init(ctx, &list);     without core/ui a click does nothing
     click: dk_preset_list_open(&list);          opens on the preset picked last
     fini:  dk_preset_list_fini(&list);

   The list must be static. Its menu is built on the first open and kept; core/ui detaches it when the module unloads. Context: ui. */
#ifndef DK_PAGE_PRESET_LIST_H
#define DK_PAGE_PRESET_LIST_H
#include <stdint.h>
#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/platform/ui.h>

typedef struct dk_preset_list {
    const char *title;
    int32_t count;
    const char *(*name)(int32_t index);
    void (*pick)(int32_t index);
    dk_ui *ui;
    dk_ui_menu *menu;
    int32_t last;
    dk_ui_menu_desc desc;
} dk_preset_list;

#define DK_PRESET_LIST(title_, count_, name_, pick_)                                               \
    {.title = (title_), .count = (count_), .name = (name_), .pick = (pick_)}

static inline void dk_preset_list_run(void *arg, int32_t index)
{
    dk_preset_list *l = (dk_preset_list *)arg;
    if (index < 0 || index >= l->count)
        return;
    l->last = index;
    dk_ui_menu_close(l->menu);
    l->pick(index);
    dk_ui_toast(l->ui, l->name(index));
}

static inline void dk_preset_list_fill(dk_ui_menu *m, void *arg)
{
    dk_preset_list *l = (dk_preset_list *)arg;
    for (int32_t i = 0; i < l->count; i++)
        dk_ui_menu_add_action(m, l->name(i), dk_preset_list_run, l, i);
}

static inline void dk_preset_list_init(dk_module_ctx *ctx, dk_preset_list *l)
{
    l->menu = 0;
    if (dk_ui_open(ctx, &l->ui) != DK_OK)
        l->ui = 0;
}

static inline void dk_preset_list_open(dk_preset_list *l)
{
    if (!l->ui)
        return;
    if (!l->menu) {
        l->desc.name = "PresetList";
        l->desc.title = l->title;
        l->desc.flags = DK_UI_WIDE;
        l->desc.fill = dk_preset_list_fill;
        l->desc.arg = l;
        l->menu = dk_ui_menu_new(l->ui, &l->desc);
        if (!l->menu)
            return;
    }
    dk_ui_menu_select(l->menu, l->last);
    (void)dk_ui_menu_open(l->menu);
}

static inline void dk_preset_list_fini(dk_preset_list *l)
{
    l->ui = 0;
    l->menu = 0;
}

#endif
