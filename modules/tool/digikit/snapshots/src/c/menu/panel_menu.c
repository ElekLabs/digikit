/* panel_menu: see panel_menu.h. */
#include "panel_menu.h"

#include <dk/shared/keys.h>

void panel_menu_clear(panel_menu *menu)
{
    menu->open = 0;
    menu->row = 0;
    menu->count = 0;
    menu->yes = (yes_key){0, 0};
}

void panel_menu_add(panel_menu *menu, uint8_t item)
{
    if (menu->count < PANEL_MENU_MAX)
        menu->item[menu->count++] = item;
}

void panel_menu_open(panel_menu *menu, uint8_t item)
{
    menu->open = menu->count > 0;
    menu->row = 0;
    menu->yes = (yes_key){0, 0};
    for (uint8_t i = 0; i < menu->count; i++)
        if (menu->item[i] == item)
            menu->row = i;
}

int panel_menu_pick(panel_menu *menu)
{
    menu->open = 0;
    return menu->item[menu->row];
}

int panel_menu_key(panel_menu *menu, uint32_t key, int down)
{
    if (key == DK_KEY_YES) {
        if (!down)
            return yes_key_release(&menu->yes) ? panel_menu_pick(menu) : -1;
        if (!menu->yes.down)
            yes_key_press(&menu->yes);
        return -1;
    }
    if (!down)
        return -1;
    if (key == DK_KEY_UP && menu->row > 0)
        menu->row--;
    else if (key == DK_KEY_DOWN && menu->row + 1 < menu->count)
        menu->row++;
    else if (key == DK_KEY_NO || key == DK_KEY_LEFT)
        menu->open = 0;
    return -1;
}

uint32_t panel_menu_first(const panel_menu *menu)
{
    return menu->row < PANEL_MENU_SHOWN ? 0u : (uint32_t)menu->row - (PANEL_MENU_SHOWN - 1u);
}
