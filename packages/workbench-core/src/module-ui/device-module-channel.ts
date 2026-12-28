// The ModuleChannel of one loaded module instance: its settings and query requests (the device's, or a memory channel in the preview) and files over
// the module's data directory.
import {
  checkSaveFiles,
  type ModuleChannel,
  type ModuleChannelEvent,
  type ModuleFileClient,
  type SaveFile,
  settingError,
  type SaveResult,
} from '@digi/module-ui';
import type { DeviceChanges } from '../modules/device-changes.ts';
import type { ModuleQueryChannel } from './device-queries.ts';
import type { ModuleSettingsChannel } from './device-settings.ts';

export interface ModuleChannelParts {
  settings: ModuleSettingsChannel;
  queries: ModuleQueryChannel;
  files: ModuleFileClient;
  /** The watch on the target: the page's repeated reads stop and start by it. */
  live?: Pick<DeviceChanges, 'subscribe'>;
  /** The host's save of files into a folder the user picks (`FsHost.saveFiles`); an app without one refuses. */
  saveFiles?: (files: SaveFile[]) => Promise<SaveResult>;
  /** Why the target takes no write now, or undefined when it takes one. A write of a setting or a file is refused with it; reads go on. */
  refusal?: () => string | undefined;
}

export function createDeviceModuleChannel({
  settings,
  queries,
  files,
  live,
  saveFiles,
  refusal,
}: ModuleChannelParts): ModuleChannel {
  const listeners = new Set<(event: ModuleChannelEvent) => void>();
  const change = async (
    write: () => ReturnType<ModuleChannel['putSetting']>,
  ): ReturnType<ModuleChannel['putSetting']> => {
    const why = refusal?.();
    return why ? { ok: false, error: settingError('busy', why) } : write();
  };
  function checkWrite() {
    const why = refusal?.();
    if (why) throw new Error(why);
  }
  return {
    describeSettings: () => settings.describeSettings(),
    getSetting: (id) => settings.getSetting(id),
    putSetting: (id, bytes, revision) => change(() => settings.putSetting(id, bytes, revision)),
    resetSetting: (id, revision) => change(() => settings.resetSetting(id, revision)),
    callQuery: (method, request) => queries.callQuery(method, request),
    listFiles: () => files.list(),
    readFile: (name) => files.read(name),
    async sendFile(job, name, bytes) {
      checkWrite();
      await files.send(name, bytes, (done, total) => {
        for (const listener of listeners) listener({ kind: 'file-progress', job, done, total });
      });
    },
    async removeFile(name) {
      checkWrite();
      await files.remove(name);
    },
    async saveFiles(list) {
      checkSaveFiles(list);
      if (!saveFiles) throw new Error('This app cannot save files.');
      return saveFiles(list);
    },
    subscribe(listener) {
      listeners.add(listener);
      const stop = live?.subscribe((state) => listener({ kind: 'live', ...state }));
      return () => {
        listeners.delete(listener);
        stop?.();
      };
    },
  };
}
