// The one line over a menu's rows when a hold greys some of them: the hold's label, once (`Loading X.syx…`). The rows carry their own
// reason as a tooltip, from the planner's `explain`.
import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';

export function holdNote(holders: (string | undefined)[]): MenuItem[] {
  const holder = holders.find((h) => h !== undefined);
  return holder ? [{ kind: 'info', label: `${holder}…` }] : [];
}
