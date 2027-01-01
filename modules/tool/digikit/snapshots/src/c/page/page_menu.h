/* page_menu: the rows of the menu of the page: the label of each and what it asks for. A new action is a row here. */
#ifndef DK_SNAPSHOTS_PAGE_MENU_H
#define DK_SNAPSHOTS_PAGE_MENU_H

enum page_menu_row {
    PAGE_MENU_EDIT,
    PAGE_MENU_SET_A,
    PAGE_MENU_SET_B,
    PAGE_MENU_MORPH,
    PAGE_MENU_COPY,
    PAGE_MENU_PASTE,
    PAGE_MENU_CLEAR,
    PAGE_MENU_ROWS
};

extern const char *const page_menu_labels[PAGE_MENU_ROWS];

#endif
