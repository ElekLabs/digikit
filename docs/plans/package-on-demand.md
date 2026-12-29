# Follow-up: load the system package only as it is needed

Status: idea agreed (Em, 2026-12-29), not started, to be worked out further. The measurements behind it are in [extensible architecture](extensible-architecture.md), "The fixed buffers of the package".

**Goal:** the system package lies on the card as one file. Only a small part of it is always in memory. The rest is loaded when it is used, and freed afterwards. This starts after the extensible architecture plan.

## Where we are

- Today the whole package is loaded at startup: about 750 KB, of which about 220 KB is buffers.
- Nothing is short of memory now, so this is not urgent. The main reason is a small core: a fault there reaches everything.
- Modules have their own 2 MB. A smaller package does not make more modules fit.

## Step 1: the spike (reading and measuring, no product code)

1. Sort every part of the package: always, at startup, while a menu is open, while a file is read, or only with some modules.
2. Measure the size of each group, and which part calls which.
3. Try one part on the emulator: the MODULES menu, loaded when it opens and freed when it closes. Measure how long it takes to open.
4. Answer three questions: does it work in safe mode, what happens if the card is slow or missing, and what happens if there is no memory?

## Two ways to compare

- **A. Parts of the package become services.** We use the loader that we have. It loads and unloads safely already. The preferred way.
- **B. The package gets sections that load on demand.** Still one file, but it needs a second kind of loading. Only if A fails for the menu in safe mode.

## Step 2: build, smallest first (each step can be merged by itself)

1. Buffers that are only held while they are used: file requests and the card scan.
2. The loader's tables, 68 KB. A design comes first, because a module could then be refused for lack of memory.
3. The menu and the MODULES list.
4. Whatever else the spike finds.

## Stop rules

- The numbers of the spike decide if it goes on.
- Stop if opening a menu gets noticeably slower, or if safe mode gets less reliable.
- No new memory manager. Parts under 4 KB stay as they are.

## Tests

- Quick tests: every request for memory fails once on purpose, and nothing is lost.
- On the emulator only: open the menu, safe mode, and start without a card.

## To decide

1. Is it right to do this after the architecture plan and before the filters?
2. How long may a menu take to open? Proposed: at most a fifth of a second.
