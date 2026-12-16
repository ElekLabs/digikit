// Finds what a user finds on the page: by role and by the name a screen reader says (the aria-label, else the text).
const ROLES: Record<string, string> = {
  switch: 'input[role=switch]',
  combobox: 'select',
  slider: 'input[type=range]',
  button: 'button',
  alert: '[role=alert]',
  status: '[role=status]',
  img: '[role=img]',
};

const nameOf = (el: Element) => el.getAttribute('aria-label') ?? el.textContent?.replace(/\s+/g, ' ').trim() ?? '';

export function allByRole(root: ParentNode, role: string, name?: string | RegExp): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(ROLES[role] ?? `[role=${role}]`)].filter((el) =>
    name === undefined ? true : typeof name === 'string' ? nameOf(el) === name : name.test(nameOf(el)),
  );
}

export function byRole(root: ParentNode, role: string, name?: string | RegExp): HTMLElement | undefined {
  return allByRole(root, role, name)[0];
}
