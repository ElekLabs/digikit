# A computer asks a service something

Status: **withdrawn** (Em, 2026-12-29), nothing built. What it wanted exists: a module with a Workbench page answers typed queries from its `.proto`, and its handlers call the service through `[[service_import]]`, as `digikit/shortcut-manager` does. The MIDI mappings get their page that way, and so does the profiler. What is left of this design is the trap below: `dk_host_register` should refuse a service.

**The need.** Two services have something to say to the Workbench: `midi` (list, change and delete mappings) and the profiler (`start`, `stop`, `state`, `read`). A module can already be asked; a service cannot.

**What is there today**

- A module registers queries. The Workbench sends a call with a request number (`MODULE_UI`, verb 5), the UI task runs it, and the Workbench fetches the answer (verb 4). There is one call at a time for the whole device. The same request sent twice runs once, and an answer that nobody fetches is dropped after 2 s (`package/module_ui/call.rs`).
- A service can have a `Command` part: `command(core, op, request, reply)` runs on its owner, in the UI task. No shipped service has one, and nothing leads to it from the computer.
- **A trap:** `dk_host_register` accepts a service, but its first command would read past the end of a list with 64 places (`IN_FLIGHT` in `package/module_cmds.rs`; services start at 64).

**The design: a second kind of receiver for the call that exists.**

1. A new verb, `SERVICE_CALL`: service (name hash), least version, request number, operation, body. It uses the same one place, the same fetch and the same 2 s.
2. The UI task looks the service up when it runs the call, not when the call arrives. A service that left in between is not found, so no old address is ever called.
3. The answers are told apart: no such service or no `Command` part; too old; busy, ask again; packages are being loaded or unloaded; and the service's own answer, unchanged.
4. `dk_host_register` refuses a service, so that the trap is closed.

| Owner | Has |
| --- | --- |
| `CallSlot` (exists) | the one call: who is asked, request number, request, answer |
| `Receiver` (new) | a module's query or a service's operation: how to run it |
| The service's `Command` part (exists) | what its operations mean, and their checks |
| `DkSession.callService` (new) | sends, fetches and asks again when busy; the same for a device and the emulator |

**Example.** The Workbench asks `midi` for operation 1 (list, from 0). It gets request number 7 and fetches answer 7: 20 mappings. If `midi` is not loaded, the answer is "no such service", and the Workbench shows the button to load it.

**Rules for a service.** An operation is safe to repeat. It is short: it runs in the UI task. A long list goes in pages (at most 149 bytes to the service and 870 back). Something that runs on, such as the profiler, also stops by itself when nobody has asked for a while: a computer can be unplugged, and then no `stop` ever comes.

**What it costs.** Limit: 300 bytes in the system package, always loaded [estimate, measured after the first part]; no new memory for requests or answers. Nothing flashed: the dispatch of `MODULE_UI` is in the package.

**Limits.** One call at a time for the whole device: about 15 a second at best [estimate], and the profiler expects 3. A `stop` can wait up to 2 s when another client left an answer unfetched; the Workbench keeps asking until it is through.

**Not part of it.** Messages that a service sends by itself, more than one call at a time, and a new command number (all but one are taken).

**Tests.** Unit: the rules of the slot with both receivers. Assembly: the `local-ping` service, whose counter shows a call that ran twice; a service that leaves with a call waiting; reload; no `Command` part; a registration that is refused. One device test on one device: the Workbench side asks `local-ping` through `DkSession`.
