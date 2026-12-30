import { buildCHarness } from "@digi/test-support/c-harness";
import { join } from "node:path";
import { test } from "vitest";

const directory = import.meta.dirname;

test("the voice host installs the types it holds again after a peer restart, once, and gates its calls on PeerLink", () => {
  buildCHarness({
    sources: [
      join(directory, "voice-reconcile.c"),
      join(directory, "../src/main/voice_host.c"),
      join(directory, "../src/main/voice_job.c"),
      join(directory, "../src/main/voice_payload.c"),
      join(directory, "../src/main/voice_reconcile.c"),
      join(directory, "../src/main/owner_map.c"),
      join(directory, "../src/main/sample_store.c"),
      join(directory, "../src/main/pump.c"),
    ],
    includes: [join(directory, "../../../../sdk/include"), join(directory, "../../../../ports/bindings/include")],
  }).run({ timeoutMs: 120_000 });
});
