// The operating system the app runs on, read once from the webview. The one place that looks at `navigator`; menus and labels take the value.
export type Platform = 'macos' | 'windows' | 'linux';

export function detectPlatform(
  nav: Pick<Navigator, 'platform' | 'userAgent'> | undefined = globalThis.navigator,
): Platform {
  const text = `${nav?.platform ?? ''} ${nav?.userAgent ?? ''}`;
  if (/Mac/i.test(text)) return 'macos';
  if (/Win/i.test(text)) return 'windows';
  return 'linux';
}

export { fileManagerName } from '@digi/module-ui/ui/file-manager-name.ts';
