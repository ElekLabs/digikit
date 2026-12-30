// The model of a menu: a list of these. Pure data, so a command list builds it without a DOM and a test reads it.
export type MenuItem =
  | {
      kind: 'action';
      id: string;
      label: string;
      shortcut?: string;
      /** A short plain sentence under the label: what the action does, when its name does not say enough. */
      detail?: string;
      disabled?: boolean;
      /** The tooltip: where a disabled item says why. */
      title?: string;
      run(): void;
    }
  | {
      kind: 'check';
      label: string;
      checked: boolean;
      detail?: string;
      disabled?: boolean;
      title?: string;
      toggle(): void;
    }
  | { kind: 'submenu'; label: string; items: MenuItem[]; detail?: string; disabled?: boolean; title?: string }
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
    case 'separator':
    case 'header':
    case 'info':
      return false;
  }
}
