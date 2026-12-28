/* The settings pages of the loaded modules that have a menu function: built on the first open and kept, and holding the module while open (module_settings.h). */
#include <stdint.h>
#include <stddef.h>
#include <dk/platform/ui.h>
#include <dk_ui_core.h>
#include "capitals.h"
#include "dkrt.h"
#include "dkm_apply.h"
#include "menu.h"
#include "module_names.h"
#include "module_settings.h"
#include "store.h"
#include "text_builder.h"

/* The settings menu of each loaded module that has a menu function, by the module's index in dkrt_module order. Each is built the first
   time the user opens it and kept. The page holds no row of the module once it is left (the module's menu function runs only while the page is open), so this menu keeps no pointer into the module's code then, and while it is open it holds the module (g_set_hold: dkrt_menu_built, then dkrt_menu_release), so the runtime does not unload or reload the module under its rows;
   a menu object that the module builds itself (dk_ui_menu_new in its menu function) is detached by core/ui when its module unloads (menu_owners.h) and holds the module for no reload. The index of a module changes when another module is unloaded, so the cache is dropped then (panel_settings). */
#define MAX_SET 16
#define NAME_ROW 32 /* a module name (31 characters at most) without its author */
/* Calls the module's menu function (dk_module.menu) at address a (DkrtModule.menu) with the module's ctx (DkrtModule.ctx) and the menu to fill: menu(ctx, menu).
   The host tests, where an address is wider than 32 bits, define their own. */
#ifndef DK_CALL_MENU
#define DK_CALL_MENU(a, c, m)                                                                      \
    ((void (*)(void *, dk_ui_menu *))(uintptr_t)(a))((void *)(uintptr_t)(c), (m))
#endif
/* The cache slot of a module's settings menu is named by the module's store path (g_set_path), not by its index in dkrt_module order, which moves when
   another module is unloaded. A menu is never freed: a slot is built once. */
static dk_ui_menu *g_set[MAX_SET];
static uint8_t g_set_path[MAX_SET][64];
static uint8_t g_set_open
    [MAX_SET]; /* 1 while the page was opened and not yet released: only then does its fill call the module */
/* The address of the module's `menu` function that the open page holds (dkrt_menu_built), 0: none. While the page is open its rows point into the module's code, so the
   runtime refuses to unload or reload the module (E_RELOAD_MENUS); settings_release gives the hold back when the page is left. */
static uintptr_t g_set_hold[MAX_SET];
static char g_set_title[MAX_SET][NAME_ROW];
static dk_ui_menu_desc g_set_desc[MAX_SET];

/* The loaded module of a store row that has a menu function: its dkrt_module index, or -1. */
int settings_module(int row, DkrtModule *mod)
{
    if (row < 0 || row >= (int)NENT)
        return -1;
    for (uint32_t k = 0; k < MAX_SET && dkrt_module(k, mod) == DKRT_OK; k++)
        if (same_text(store_row(row)->path, mod->path, 63))
            return mod->menu && mod->state == DKRT_MOD_LOADED ? (int)k : -1;
    return -1;
}

/* The fill of a module's settings menu: the module adds the rows. ctx is the cache slot; the module is found by the path the slot holds. */
static void fill_settings(dk_ui_menu *m, void *ctx)
{
    static DkrtModule mod;
    uint32_t slot = (uint32_t)(uintptr_t)ctx;
    /* The rows a module adds hold pointers into its code (callbacks) and data. They exist only while the page is open: g_set_open is set at the open and cleared
       when the page is left (settings_release), and a fill after that, or one for a module that is gone, adds a text row only. So the page keeps no pointer into a
       module that can be unloaded. */
    if (g_set_open[slot])
        for (uint32_t k = 0; dkrt_module(k, &mod) == DKRT_OK; k++)
            if (same_text(mod.path, g_set_path[slot], 63)) {
                if (mod.menu) {
                    DK_CALL_MENU(mod.menu, mod.ctx, m);
                    return;
                }
                break;
            }
    dk_ui_menu_add_text(m, g_set_open[slot] ? "MODULE NOT LOADED" : "CLOSED");
}

/* The page of a slot that was left: fill it again without the module, which drops the module's rows. All of them at once. */
void settings_release(void)
{
    for (int k = 0; k < MAX_SET; k++)
        if (g_set_open[k] && (!g_set[k] || !dk_ui_menu_is_open(g_set[k]))) {
            g_set_open[k] = 0;
            if (g_set[k])
                dk_ui_menu_refresh(
                    g_set
                        [k]); /* the rows of the module are gone before the module can be unloaded */
            if (g_set_hold[k]) {
                dkrt_menu_release(g_set_hold[k], 0);
                g_set_hold[k] = 0;
            }
        }
}

/* The UI loop's per-pass call while a settings page is open: release the pages the user left. */
static void settings_poll(void)
{
    settings_release();
    for (int k = 0; k < MAX_SET; k++)
        if (g_set_open[k])
            return;
    dkrt_poll_remove((uintptr_t)settings_poll);
}

/* The cache slot of the module at store path p: the slot that holds it, else a free one (taken for it), else -1. */
static int settings_slot(const uint8_t *p)
{
    for (int s = 0; s < MAX_SET; s++)
        if (g_set_path[s][0] && same_text(g_set_path[s], p, 63))
            return s;
    for (int s = 0; s < MAX_SET; s++)
        if (!g_set_path[s][0]) {
            for (int c = 0; c < 63 && p[c]; c++)
                g_set_path[s][c] = p[c];
            return s;
        }
    return -1;
}

void open_settings(int row)
{
    if (dkm_apply_running(dkm_apply_get()))
        return;
    static DkrtModule mod;
    if (settings_module(row, &mod) < 0)
        return;
    int k = settings_slot(mod.path);
    if (k < 0)
        return;
    if (!g_set[k]) {
        /* the title is the module's name of its header; for a file without one, its id without the author (digikit/remote: REMOTE). The wide title bar holds 28 characters; the stock bar cuts a longer one at the start with '..' */
        const uint8_t *name = store_row(row)->name;
        int len = path_len(name, DKRT_SCAN_NAME);
        if (!len) {
            int from = 0;
            for (int c = 0; c < 32 && mod.name[c]; c++)
                if (mod.name[c] == '/')
                    from = c + 1;
            name = mod.name + from;
            len = path_len(name, NAME_ROW - 1);
        }
        copy_text((uint8_t *)g_set_title[k], NAME_ROW, "");
        for (int c = 0; c < len; c++)
            g_set_title[k][c] = upper((char)name[c]);
        g_set_desc[k].name = "DigikitModuleMenu";
        g_set_desc[k].title = g_set_title[k];
        g_set_desc[k].flags = DK_UI_WIDE;
        g_set_desc[k].fill = fill_settings;
        g_set_desc[k].arg = (void *)(uintptr_t)k;
        g_set[k] = dk_ui_menu_new(menu_ui(), &g_set_desc[k]);
        if (!g_set[k])
            g_set_path[k][0] = 0; /* the slot is free again */
    }
    if (g_set[k]) {
        if (!g_set_hold[k]) {
            g_set_hold[k] =
                (uintptr_t)mod
                    .menu; /* before the module adds its rows: the module stays loaded while the page is open */
            dkrt_menu_built(g_set_hold[k], 0);
        }
        g_set_open[k] = 1;
        dkrt_poll_add((uintptr_t)settings_poll);
        dk_ui_menu_open(g_set[k]);
    }
}
