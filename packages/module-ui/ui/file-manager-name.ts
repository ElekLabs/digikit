/** The operating systems whose file manager has its own name. */
export type FileManagerPlatform = 'macos' | 'windows' | 'linux';

/** What the platform calls its file manager, for "Show in …". */
export function fileManagerName(platform: FileManagerPlatform): string {
  return platform === 'macos' ? 'Finder' : platform === 'windows' ? 'Explorer' : 'File Manager';
}
