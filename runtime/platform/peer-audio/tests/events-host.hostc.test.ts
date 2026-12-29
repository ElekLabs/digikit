import { buildCHarness } from "@digi/test-support/c-harness";
import { join } from "node:path";
import { test } from "vitest";

const directory = import.meta.dirname;

test("the MAIN drain of the peer events gives each step and record once, gates on the listener and restarts with a new boot", () => {
  buildCHarness({
    sources: [
      join(directory, "events-host.c"),
      join(directory, "../src/main/events.c"),
    ],
    includes: [join(directory, "../../../../sdk/include")],
  }).run({ timeoutMs: 120_000 });
});
