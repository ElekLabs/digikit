// Which action a key press means in a menu, and whether the menu consumes the key. Pure, so a test reads it without a DOM.
// A submenu is DOM-nested in its parent menu, so a key it does not use would bubble up and act there: a submenu consumes every
// key except Tab, which closes the whole chain and moves focus on.
import type { MenuItem } from './menu-item.ts';

export type MenuKeyAction =
  | 'next'
  | 'prev'
  | 'first'
  | 'last'
  | 'activate'
  | 'openSubmenu'
  | 'closeSubmenu'
  | 'closeAll'
  | 'typeahead'
  | 'ignore';

export interface MenuKeyDecision {
  action: MenuKeyAction;
  /** Stop the event here: it does not bubble to the parent menu. Also true for a key the action does not use, in a submenu. */
  stop: boolean;
}

export function menuKeyAction(
  key: string,
  context: { item: MenuItem | undefined; isSubmenu: boolean },
): MenuKeyDecision {
  const { item, isSubmenu } = context;
  const own = (action: MenuKeyAction): MenuKeyDecision => ({ action, stop: true });
  switch (key) {
    case 'Tab':
      return { action: 'closeAll', stop: false };
    case 'ArrowDown':
      return own('next');
    case 'ArrowUp':
      return own('prev');
    case 'Home':
      return own('first');
    case 'End':
      return own('last');
    case 'Enter':
    case ' ':
      return own('activate');
    case 'ArrowRight':
      return item?.kind === 'submenu' ? own('openSubmenu') : { action: 'ignore', stop: isSubmenu };
    case 'ArrowLeft':
    case 'Escape':
      return own(isSubmenu ? 'closeSubmenu' : 'closeAll');
    default:
      // a letter may or may not match a row: the menu consumes it when it does; a submenu consumes it either way
      return { action: key.length === 1 ? 'typeahead' : 'ignore', stop: isSubmenu };
  }
}
