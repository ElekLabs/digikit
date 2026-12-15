# Merge workflow for parallel sessions

Status: proposal (2026-12-16). Nothing here is built yet. Em decides the open questions at the end.

## Background

- Many sessions work in parallel lanes (git worktrees). Today a keeper session hands out one global merge slot (`.git/merge-slot.json`)
  and watches CI by hand.
- Device tests need the stock firmware, so they run only locally, never in CI.
- CI runs unit, host, lint and the object checks. Since #1214, CI builds and publishes the core objects in a toolchain image.
- Integration in CI is parked: [ci-integration](ci-integration.md).

## What went wrong in one day

- Most lost time was device re-proofs after unrelated merges. Every merge to main made every other pending device gate stale, so each
  waited for the slot and ran again.
- Main broke at integration level in ways CI could not see: stale goldens, stale sidecars, a CLI strip-only break, a desktop build
  break and a coverage leak into host tests. Each cost a fix round and more re-proofs.
- Coordination was by hand: slot messages, and retries after main moved.
- There were too many concurrent sessions for one integrator. Industry guidance is about 3 to 4 parallel agents per human integrator.

## Proposal

In priority order. Each item says what changes, for whom, the cost and the payoff.

### 1. The device overlap rule (immediate, no tooling)

- **What:** a pull request whose local device gate passed merges on that gate plus green CI, unless what landed on main since its gate
  overlaps its areas. Then only the overlapping device tasks are re-proved.
- **Overlap** means the same Nx project, service or module, or a shared interface: the runtime ABI and version, the SDK headers and
  `sdk/decl`, the `ports/` and `devices/` data, the test session layer (`packages/dk-session`, `packages/test-support`), and the emulator.
- Later the coverage map decides it (test impact analysis, agreed: file-level selection), so the rule becomes a computed set.
- After any merge of main into a branch, `test:integration` reruns on the merged head. This rule exists already.
- **For whom:** every session and the keeper. The session lists the commits on main since its gate and names the overlap, or none, in
  the pull request text.
- **Cost:** a judgement per pull request until the coverage map exists. A missed overlap lets a combination bug reach main (item 5
  catches it).
- **Payoff:** removes most re-proofs. An unrelated merge no longer invalidates a passed gate.

### 2. GitHub's native merge queue (this week)

- **What:** branch protection "Require merge queue" on `main`. The workflows gain the `merge_group` trigger. The required checks are
  `commits`, `objects` and `test`. `objects-publish` stays push-only.
- Sessions queue with `gh pr merge --auto` only after their device gate (and any overlap re-proof) is green, and with Em's OK.
- The queue tests each pull request against main plus the pull requests ahead of it, and merges automatically. This is the
  integration with the other queued changes that a stale gate never saw.
- Settings to choose: build concurrency, batch size, merge method (merge commit).
- **For whom:** replaces the merge slot and the keeper's CI watching. Sessions stop asking for a slot.
- **Cost:** a branch protection change, a trigger line per workflow, and one test pull request through the queue. CI minutes grow with
  each queue run.
- **Payoff:** no hand-run ordering, no retry after main moved, and CI tests the result of the merge, not the branch alone.
- It is not `gh stack`. Stacked pull requests are a separate, optional authoring tool and change nothing here.

### 3. Integration tests in CI (after its measurement run)

See [ci-integration](ci-integration.md) "Order". With integration in the required checks, the queue catches the integration-level
breaks of one day ago before they reach main.

- **Cost:** CI time (unmeasured; the measurement run comes first) and the cache work in that plan.
- **Payoff:** the main breaks listed above become red queue entries.

### 4. Interface-first sequencing

- **What:** a pull request that changes a shared interface (the list under item 1) merges first. Before merging it announces itself to
  all sessions, so they merge main early and rerun `test:integration` on the merged head.
- **For whom:** the author of the interface change and every session with open lanes.
- **Cost:** one announcement, and a short wait for the interface change to go ahead of the queue.
- **Payoff:** breaks from interface drift show up in the lane that can fix them, not in the queue.

### 5. A milestone main verification

- **What:** at each milestone, or when Em asks, one full device run on main catches combination bugs. If it is red, bisect the merges
  since the last green run.
- **Cost:** one full device run per milestone (see [testing](../TESTING.md) "Test levels").
- **Payoff:** bounds the risk that item 1 accepts. The bisect range is the merges since the last green run.

### 6. The session ceiling

- **What:** about 3 to 4 concurrent implementation sessions per integrator (agreed with Em).
- **For whom:** the keeper and Em, who decide how many lanes run.
- **Cost:** less parallel throughput on paper.
- **Payoff:** fewer overlapping changes, fewer stale gates, and a review load one person can carry.

## Order

1. Item 1 now, as the working rule.
2. Item 2 this week: enable the queue on a test pull request, then switch the protection on.
3. Item 3 after the CI integration measurement run.
4. Items 4 to 6 are practice, in effect with item 1.

## Open questions for Em

1. The required checks list: `commits`, `objects` and `test`, or fewer at first.
2. Batch size: 1 (each pull request alone against the queue ahead of it) or more (faster, and a red batch needs splitting).
3. May a docs-only pull request skip Em's OK? Proposed no: Em approves every merge today.

## References

- [Managing a merge queue](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-a-merge-queue) (GitHub docs)
- [About stacked pull requests](https://docs.github.com/pull-requests/get-started/about-stacked-prs) (GitHub docs)
- [Merge Queues for Large Monorepos](https://aviator.co/blog/merge-queues-for-large-monorepos) (Aviator)
- [How to Run a Multi-Agent Coding Workspace](https://augmentcode.com/guides/how-to-run-a-multi-agent-coding-workspace) (Augment)
