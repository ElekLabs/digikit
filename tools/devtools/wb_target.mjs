// The target rule of the wb commands that need a named target (`store`, `log`): exactly one of --port and --emu. The default MIDI port of wb
// is not taken for them, so that no command reaches a device nobody named.

/** Why the command `what` is refused before anything is opened, or undefined. `portGiven` says that `--port` was on the command line. */
export function targetError(what, opts, portGiven) {
  if (opts.emu && portGiven) return `${what} take one target: --port or --emu, not both`;
  if (!opts.emu && !(portGiven && opts.port.trim()))
    return `${what} need a target: --port SUB (a part of the MIDI port name) or --emu [--run-dir DIR]`;
  return undefined;
}
