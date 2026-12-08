// A path of the workbench: PathText with the clipboard and the name of the platform's file manager filled in.
import { PathText, type PathTextProps } from '@digi/module-ui/ui';
import { copyToClipboard } from '../../src/clipboard.ts';
import { fileManagerName, type Platform } from '../../src/platform.ts';

export default function FilePath(props: Omit<PathTextProps, 'copy' | 'fileManager'> & { platform: Platform }) {
  return <PathText {...props} copy={copyToClipboard} fileManager={fileManagerName(props.platform)} />;
}
