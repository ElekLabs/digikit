# Module tags: a tags service, a tag manager tool and the menu filter

Status: future plan, 2026-12-15. Not started. Sequenced after the design-system plan (`docs/design/design-system.md`, branch `feat/ds-layout`, not on main yet) and after the DIGIKIT menu redesign, which gives the menu its LEFT panel.
Facts: [finding 204](../findings/204-stock-side-panels-browsers-tags.md) (stock side panels, TagSelector, tag tables).

## 1. Goal and boundaries

The user can tag modules ("drum", "lofi"), and the DIGIKIT menu filters its list by type and by tag. Everything is a module:

- A **tags service** (a `.dks`) owns the data.
- A **tag manager tool** (a `.dkm` tool) shows and edits vocabularies and assignments per kind: add, rename and remove tags, with counts.
- The **DIGIKIT menu** filters and tags through optional imports of the service. With the service absent, the imports bind to their absent stubs and the tag UI is not shown (the mechanism of [MODULES.md](../MODULES.md) "Optional providers, built": the imports carry `requires` and `absent` in `sdk/decl/imports/<service>.toml`; the stub returns the `absent` value, `DK_E_MISSING`, or nothing; `dk_<service>_open` returns `DK_E_MISSING` and a module that can run without the service records nothing).

The core runtime and the system package stay out of it. The service is a normal service: it declares its record kinds and resources in `module.toml` (`[[service.record]]`, `[[service.resource]]`; [ARCHITECTURE.md](../ARCHITECTURE.md) "Resources and claims") and follows the digikit-service skill.

## 2. Data model

- A **vocabulary per subject kind**: modules first; samples, projects, presets, LFO shapes and others later. A vocabulary has at most 32 names, so one set of tags is one 32-bit mask, as in stock (finding 204).
- **Assignments** are a mapping `(kind, id) -> mask` kept by the service. Modules are packed files and are never rewritten for tags.
- **Defaults** are data in the module: `module.toml` gets `tags = ["drum", "lofi"]`, and `patchkit pack` writes them into the module (a names list, not masks, because masks depend on the user's vocabulary). The service stores only the user's changes on top: tags added and tags removed per subject. The effective set is `(defaults + added) - removed`, so a module update can improve its defaults without losing edits.
- A default tag whose name is not in the vocabulary is added to it when the module is first seen, if there is room; if the vocabulary is full, the default is skipped and counted (shown in the manager).
- Subject ids: for modules, the module id (`kind/author/name`) hashed as other keys are (`hash24`); the name list is kept beside the hash so the manager can show a removed module's leftover edit.

## 3. Storage and limits

- One file on the card, written by the service's own I/O step through `dk_files_open` (the way the project service stores its data, [digikit-project.md](../design/digikit-project.md)). Format: a header with a version and a checksum, then per kind the vocabulary (up to 32 names, up to 16 characters) and the edit rows. Exact folder: decided with the card layout of the project service **[O]**.
- Size: a kind costs at most 32 x 17 bytes of names; an edit row is 4 bytes of hash, 4 bytes added, 4 bytes removed. A card with 500 tagged modules is about 6 KiB. The resident table is claimed from the service's own pool (`[[service.resource]]`), so the loader refuses a module set that would not fit rather than the service failing later.
- Module **removed**: its edit row stays (a module that comes back keeps its tags); the manager offers "clean up" to drop rows of modules not on the card.
- Module **updated**: defaults are re-read; edits stay.
- Tag **renamed**: the name changes in the vocabulary only; masks are by bit, nothing else is rewritten.
- Tag **deleted**: the bit is cleared in every row of the kind, in one pass, and the name slot becomes free for reuse. A confirm names the count of subjects that lose it.
- Vocabulary **full** (32 names): adding is refused with a message; the manager points to delete or rename.
- Writes: on change, after a short delay, as one file replace (write then rename, as other card writes do); a failed write keeps the change in memory and shows an error in the manager.

## 4. SDK surface sketch

A small set of imports in `sdk/decl/imports/tags.toml`, `provided = true`, `service = "tags"`, with `requires` and `absent` so the menu binds to stubs when the service is not there. Each import carries `doc`, `params`, `returns`, `since` and `context` for Doxygen like every SDK symbol (MODULES.md "Optional providers, built").

| Import | What it does | Absent stub |
| --- | --- | --- |
| `dk_tags_open(ctx, &handle)` | open a handle in `init` | `DK_E_MISSING` |
| `dk_tags_name(h, kind, bit, out, len)` | read one name of a kind's vocabulary; the count through `dk_tags_count` | `0` |
| `dk_tags_get(h, kind, id)` | the effective mask of a subject | `0` |
| `dk_tags_set(h, kind, id, mask)` | set a subject's mask (the service stores the difference to the defaults) | `DK_E_MISSING` |
| `dk_tags_match(h, kind, mask, none, out, cap)` | list subjects with all bits of `mask` (or untagged when `none`) | `0` |
| `dk_tags_edit_vocab(h, kind, op, bit, name)` | add, rename, remove (the manager's calls) | `DK_E_MISSING` |

The menu calls `dk_tags_open` in `init` and treats `DK_E_MISSING` as "no tag UI". It does not fail its load (an optional use; MODULES.md "Optional providers, built"). The service has its own version (`[module].version` of its `module.toml`); every import has a `since` on that scale ([sdk-versioning-by-service.md](sdk-versioning-by-service.md) rules, `sdk/decl/version.toml`). A new import appends at the end; a changed one breaks the MINOR while the SDK is 0.x.

## 5. UI

Design-system components, stock look and feel and stock defaults (finding 204). Built with stories first, then on the device.

- **`tag_selector`**: the 3 x 6 grid of tri-state boxes over up to 32 names (names cut at 35 px, scrollbar over 18). Keys: UP/DOWN 1 (FUNC: a page), LEFT/RIGHT -6/+6, YES toggles the cell, `<SAVE>` (top and bottom), `<RESET>`, `<CLEAR>`, NO cancels. Several subjects edit at once: none, some or all have the tag; YES on "some" sets all. The names come from the service's vocabulary.
- **The menu's LEFT side panel** (`side_panel`, `check_list`, `filter_panel`). Items: FILTER > TYPE always (machine, fx, tool, service, from the module header, no service needed), FILTER > TAGS (the vocabulary, with `<CLEAR>` and NO TAG) only when the service is present, SORT, and SEARCH later. LEFT opens, RIGHT or NO returns, as stock. The right panel gets EDIT TAGS (only with the service) which opens the selector.
- **The tag manager tool** screens: a kind list; a vocabulary list with counts per tag (add, rename with the stock name editor, remove with a confirm); a subjects list for one tag. All built from the same list and panel components.
- Not stock: our vocabularies are ours (section 7); no per-row tag text beyond what the menu already shows.

## 6. Testing

Test pyramid, lowest level that can see each assertion; no tests of wiring.

- **Unit** (service crate, beside the code): the defaults-plus-edits merge (a default added, a user removal kept across a module update, a removed default); mask filtering (all bits, none, empty vocabulary); tag delete clears the bit everywhere; vocabulary full; the file format round trip with a bad checksum refused.
- **Contract**: the service's imports against `sdk/decl` (the one-to-one declaration tests that exist for services), including the absent stubs.
- **Stories**: `tag_selector` (none, some and all states, 32 names, scrollbar) and the manager screens, in the design-system story host.
- **Device**: one scenario: tag a module in the menu, filter by it, restart, filter again. Run once at a milestone, with an estimate sent first.

## 7. Stock interop

Stock sound and kit tags stay stock's: their vocabularies are fixed per device in firmware (32 static names; DN2's set differs) and the library stores their masks. We neither read nor write them. Our vocabularies are ours and start empty except for the defaults modules declare. The two sets show in different places (stock managers, DIGIKIT menu), so there is no mixing.

## 8. Performance and size on device

- 4 bytes per tagged subject; up to 32 short names per kind (16 characters).
- Filtering is one AND per row; a menu of a few hundred modules filters in well under a millisecond.
- The service answers from memory; only a change writes the card.
- Disabled (service absent): no cost to the menu beyond the stubs.

## 9. Phases and open questions

Phases:

1. **Service and data model**: the service, the file, the defaults in the manifest and `patchkit pack`, the imports and their unit and contract tests. Needs the loaded-services mechanism only (exists).
2. **`tag_selector` and the menu filter**: needs the design-system plan and the menu redesign (LEFT panel, `has_left` in the UI wrapper). Stories, then one device run.
3. **The tag manager tool**: depends on phases 1 and 2.
4. **Other subject kinds**: samples, projects, presets, LFO shapes; each kind adds an id scheme and a vocabulary, no new service surface.

Open questions:

- A vocabulary per device or one shared (shared is simpler for the workbench; stock's set differs per device).
- Whether tags travel with a project (export and import), and how a project's tags merge on another card.
- Sync with the workbench later (the workbench reading and writing the file over the card or the link).
- Where the file lives on the card (section 3).
- A default tag set for our own modules: who curates it.
