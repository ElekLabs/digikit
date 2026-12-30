// The menus' own popovers: Popover marks its element with this class, so "a menu is open" asks for these and not for any other popover
// of the page.
export const MENU_POPOVER_CLASS = 'popover';

/** A menu (a menu button's, a submenu, the Rename field) is open. */
export const menuOpen = (): boolean => document.querySelector(`.${MENU_POPOVER_CLASS}:popover-open`) !== null;
