import type { ModuleChannel } from './module-channel.ts';

/**
 * The channel of one open page, its requests one after another: the device runs one module call at a time, so a write the user makes must not
 * meet a repeated read on the way and be answered busy. `wrote` hears of every write of a setting or a file, before and after it.
 */
export function inTurn(channel: ModuleChannel, wrote: () => void): ModuleChannel {
  let turn: Promise<unknown> = Promise.resolve();
  const next = <T>(run: () => Promise<T>): Promise<T> => {
    const result = turn.then(run);
    turn = result.catch(() => {});
    return result;
  };
  const write = <T>(run: () => Promise<T>): Promise<T> => {
    wrote();
    return run().finally(wrote);
  };
  return {
    describeSettings: () => next(() => channel.describeSettings()),
    getSetting: (id) => next(() => channel.getSetting(id)),
    putSetting: (id, bytes, revision) => write(() => next(() => channel.putSetting(id, bytes, revision))),
    resetSetting: (id, revision) => write(() => next(() => channel.resetSetting(id, revision))),
    callQuery: (method, request) => next(() => channel.callQuery(method, request)),
    // files take their own time: a long transfer must not hold the page's reads and writes
    listFiles: () => channel.listFiles(),
    readFile: (name) => channel.readFile(name),
    sendFile: (job, name, bytes) => write(() => channel.sendFile(job, name, bytes)),
    removeFile: (name) => write(() => channel.removeFile(name)),
    saveFiles: (files) => channel.saveFiles(files),
    subscribe: (listener) => channel.subscribe(listener),
  };
}
