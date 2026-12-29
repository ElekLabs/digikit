// The one line over a menu's rows when a hold greys some of them: the hold's label, once (`Loading X.syx…`). The rows carry their own
// reason as a tooltip, from the planner's `explain`.
import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';

/** A row of a command: grey while the planner does not enable it, and then its tooltip says why. */
export function row(
  explained: { enabled: boolean; reason?: string },
  detail?: string,
): { disabled: boolean; detail: string | undefined; title: string | undefined } {
  return {
    disabled: !explained.enabled,
    detail,
    title: explained.enabled ? undefined : explained.reason,
  };
}

export function holdNote(holders: (string | undefined)[]): MenuItem[] {
  const holder = holders.find((h) => h !== undefined);
  return holder ? [{ kind: 'info', label: `${holder}…` }] : [];
}
