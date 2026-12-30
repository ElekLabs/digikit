import { buildCHarness } from "@digi/test-support/c-harness";
import { join } from "node:path";
import { test } from "vitest";

const directory = import.meta.dirname;

test("the block interrupt posts the queued sample chunks to the mailbox one for each peer answer, and the task's commands wait only for their own entry's chunks", () => {
  buildCHarness({
    sources: [
      join(directory, "pump-host.c"),
      join(directory, "../src/main/transport.c"),
      join(directory, "../src/main/pump.c"),
      join(directory, "../src/main/peer_link.c"),
      join(directory, "../src/main/peer_heartbeat.c"),
    ],
    includes: [join(directory, "../../../../sdk/include"), join(directory, "../../../../ports/bindings/include")],
  }).run({ timeoutMs: 120_000 });
});
