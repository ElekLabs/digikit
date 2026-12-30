import { buildCHarness } from "@digi/test-support/c-harness";
import { join } from "node:path";
import { test } from "vitest";

const directory = import.meta.dirname;

test("the MAIN sample store reserves, streams, folds, publishes and clears over the shared mailbox as SampleStore 1.0 says", () => {
  buildCHarness({
    sources: [
      join(directory, "sample-store.c"),
      join(directory, "../src/main/owner_map.c"),
      join(directory, "../src/main/sample_store.c"),
      join(directory, "../src/main/pump.c"),
    ],
    includes: [join(directory, "../../../../sdk/include"), join(directory, "../../../../ports/bindings/include")],
  }).run({ timeoutMs: 120_000 });
});
