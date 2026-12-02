// The model of a menu: a list of these. Pure data, so a command list builds it without a DOM and a test reads it.
export type MenuItem =
  | { kind: 'action'; id: string; label: string; shortcut?: string; disabled?: boolean; run(): void }
  | { kind: 'check'; label: string; checked: boolean; detail?: string; disabled?: boolean; toggle(): void }
  | { kind: 'submenu'; label: string; items: MenuItem[]; detail?: string; disabled?: boolean }
  | { kind: 'separator' }
  | { kind: 'header'; label: string }
  | { kind: 'info'; label: string; detail?: string };

/** Whether the keyboard can land on the item: a header, a separator, an info line or a disabled item cannot be chosen. */
export function isNavigable(item: MenuItem): boolean {
  switch (item.kind) {
    case 'action':
    case 'check':
    case 'submenu':
      return !item.disabled;
    default:
      return false;
  }
}
