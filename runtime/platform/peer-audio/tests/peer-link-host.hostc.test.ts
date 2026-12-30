import { buildCHarness } from "@digi/test-support/c-harness";
import { join } from "node:path";
import { test } from "vitest";

const directory = import.meta.dirname;

test("PeerLink moves through offline, booting, running, lost and recovering, watches the heartbeat and bounds the wait", () => {
  buildCHarness({
    sources: [
      join(directory, "peer-link-host.c"),
      join(directory, "../src/main/peer_link.c"),
      join(directory, "../src/main/peer_heartbeat.c"),
    ],
    includes: [join(directory, "../../../../sdk/include"), join(directory, "../../../../ports/bindings/include")],
  }).run({ timeoutMs: 120_000 });
});
