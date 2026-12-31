// The app's content policy plays media from `blob:` addresses, not from `data:` ones: a sound of a result becomes a blob.
import type { SoundSource } from '@digi/workbench-core/ui/dsp-report/sound-source.ts';

type ObjectUrls = Pick<typeof URL, 'createObjectURL' | 'revokeObjectURL'>;

export const blobSound =
  (urls: ObjectUrls = URL): SoundSource =>
  (embedded) => {
    const [head = '', body = ''] = embedded.split(',');
    const bytes = Uint8Array.from(atob(body), (char) => char.charCodeAt(0));
    const url = urls.createObjectURL(new Blob([bytes], { type: head.slice('data:'.length).split(';')[0]! }));
    return { url, release: () => urls.revokeObjectURL(url) };
  };
