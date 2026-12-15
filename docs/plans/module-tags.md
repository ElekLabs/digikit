# Module tags: a tags service, a tag manager tool and the menu filter

Status: future plan, 2026-12-15. Not started. Sequenced after the design-system plan (`docs/design/design-system.md`, branch `feat/ds-layout`, not on main yet) and after the DIGIKIT menu redesign, which gives the menu its LEFT panel.
Facts: [finding 204](../findings/204-stock-side-panels-browsers-tags.md) (stock side panels, TagSelector, tag tables).

## 1. Goal and boundaries

The user can tag modules ("drum", "lofi"), and the DIGIKIT menu filters its list by type and by tag. Everything is a module:

- A **tags service** (a `.dks`) owns the data.
- A **tag manager tool** (a `.dkm` tool) shows and edits vocabularies and assignments per kind: add, rename and remove tags, with counts.
- The **DIGIKIT menu** filters and tags through the service. If the service is not on the card, the menu shows no tag UI and still works.

The core runtime and the system package stay out of it. Tags are user state in a file the service owns. They are not module records: modules are not rewritten, and the service's `[[service.record]]` and `[[service.resource]]` entries describe nothing about tags.

**Prerequisite: optional needs on a service.** Today only providers inside the firmware image (`core/ui`, `core/input`, `core/usb-bulk`, `core/dsp-link`, `core/sdhc-large`) can be missing: their imports in `sdk/decl` carry `requires` and `absent`, and a missing one binds to a stub that answers "not here" ([MODULES.md](../MODULES.md) "Optional providers, built"). A `.dks` service's functions are marked `provided = true`, but no import of a service can be optional yet. [MODULES.md](../MODULES.md) "Registry" (R12) plans it: the packer splits hard needs (the load is refused before any code runs) from optional needs (a stub is bound when the service is absent). That work, not built, must land first. It also decides one point this plan needs: the plan assumes an optional need does not make the service load by itself ("a service loads only when a selected module needs it"; the menu's optional need does not count). The user installs the tags service on purpose, and the menu then sees it. If R12 decides otherwise, the menu would pull the service in and the "absent" case would never happen on a card that has the file; revisit then.

## 2. Data model

- A **vocabulary per subject kind**: modules first; samples, projects, presets, LFO shapes and others later. At most 32 names per vocabulary, so a set of tags is one 32-bit mask, as in stock (finding 204). A tag's id is its bit number (0..31) in that vocabulary, assigned by the service when the name is added and never reused for another name while any row still uses it. There are no hashes for tags.
- **Assignments** are a mapping `(kind, subject) -> mask` kept by the service. A subject is named by its stored id string (for a module, `kind/author/name`), not by a hash, so two subjects cannot collide.
- **Defaults** are data in the module: `module.toml` gets `tags = ["drum", "lofi"]`. The build packs them into the module's header table (`packages/dkheader`, the one implementation of that format), and the runtime's module directory shows them to the service, which asks for them by module. Rejected: the menu passes the defaults in. It would mean every caller must pass them and the tag manager would not see them; one source in the file is simpler and the same for every caller.
- **Edits** the service stores per subject: tags added and tags removed. The effective set is `(defaults + added) - removed`.
- **Resolving a default name to a bit, once.** The vocabulary keeps, besides its names, two lists: _aliases_ (an old name the user renamed away from, pointing at the bit) and _tombstones_ (a name the user deleted). When the service meets a default name, it looks in this order: the vocabulary (by name or alias) gives its bit; a tombstone means skip it; otherwise it adds the name if there is room. The answer is kept in the vocabulary, so a name is resolved once per vocabulary, that is once per card, not once per module and not at every start. A module update that brings a new default name resolves that name once; names the user already renamed or deleted keep their state. The user adding a deleted name by hand removes its tombstone.
- If the vocabulary is full when a default is first met, the default is skipped, and the manager lists the skipped ones.

## 3. Storage and limits

- **Where the tags live:** one file on the card, written by the service's own I/O step. The repo's way is `dk_files_create` with `DK_FILE_REPLACE`: the old file stays whole until the new one is closed, then replaces it ([digikit-project.md](../design/digikit-project.md) I/O step). Header: a version and a checksum. Then per vocabulary: its names, aliases and tombstones; then the subject rows. The folder is decided with the card layout of the project service **[O]**.
- **Size (module vocabulary):** a vocabulary holds up to 32 names of up to 16 characters, plus aliases and tombstones, up to 32 more of 16 characters each: about 1.1 KiB. A subject row is the id string (up to 40 characters) plus 4 bytes added and 4 bytes removed: about 48 bytes. 500 tagged modules are about 24 KiB on the card and the same in memory while the service runs. A smaller in-memory form is possible later; it is not needed now.
- **Limits are the service's own.** The packer does not yet write pools into the header table and the loader refuses nothing for resources ([ARCHITECTURE.md](../ARCHITECTURE.md) "Resources and claims"). So the service checks its own limits and answers "full" to the caller.
- **Module removed:** its row stays, so a module that comes back keeps its tags. The manager offers "clean up" to drop rows of modules that are not on the card.
- **Module updated:** defaults are read again; edits stay (section 2).
- **Module id changed** (renamed or moved to another author): see the open questions; until decided, its row is orphaned.
- **Tag renamed:** the name changes and the old name becomes an alias. No row changes.
- **Tag deleted:** the bit is cleared in every row of the vocabulary in one pass, the name becomes a tombstone, and the bit may be reused after that. A confirm names how many subjects lose it.
- **Vocabulary full:** adding is refused with a message that points to delete or rename.
- **Write failures:** the change stays in memory and the manager shows an error; the next change writes again.

## 4. What the service must offer

Capabilities, not signatures; the import list and its versions come with the SDK work (per-service versions, [sdk-versioning-by-service.md](sdk-versioning-by-service.md); every symbol Doxygen-documented).

The menu must be able to:

- list a kind's vocabulary (the names);
- read the tags of one subject;
- list the subjects that have all of a set of tags, or none (untagged);
- set the tags of one subject or of several.

The tag manager must also be able to:

- add, rename and remove tags in a vocabulary;
- count the subjects per tag;
- list the default tags that were skipped, and clean up rows of absent modules.

If the service is missing, each of these must have an answer that means "not here" (this is the stub of the prerequisite), and the menu hides the tag UI on that answer.

## 5. UI

Design-system components, stock look and feel and stock defaults (finding 204). Built with stories first, then on the device.

- **`tag_selector`**: the 3 x 6 grid of tri-state boxes over up to 32 names (names cut at 35 px, scrollbar over 18). Keys: UP/DOWN 1 (FUNC: a page), LEFT/RIGHT -6/+6, YES toggles the cell, `<SAVE>` (top and bottom), `<RESET>`, `<CLEAR>`, NO cancels. Several subjects edit at once: none, some or all have the tag; YES on "some" sets all. The names come from the service's vocabulary.
- **The menu's LEFT side panel** (`side_panel`, `check_list`, `filter_panel`). Items: FILTER > TYPE always (machine, fx, tool, service, from the module header, no service needed), FILTER > TAGS (the vocabulary, with `<CLEAR>` and NO TAG) only when the service is present, SORT, and SEARCH later. LEFT opens, RIGHT or NO returns, as stock. The right panel gets EDIT TAGS (only with the service) which opens the selector.
- **The tag manager tool** screens: a kind list; a vocabulary list with counts per tag (add, rename with the stock name editor, remove with a confirm); a subjects list for one tag. All built from the same list and panel components.
- Not stock: our vocabularies are ours (section 7); no per-row tag text beyond what the menu already shows.

## 6. Testing

Test pyramid, lowest level that can see each assertion; no tests of wiring.

- **Unit** (service crate, beside the code): the defaults-plus-edits merge (a default added, a user removal kept across a module update, a removed default); mask filtering (all bits, none, empty vocabulary); tag delete clears the bit everywhere; vocabulary full; the file format round trip with a bad checksum refused.
- **Contract**: the service's imports against `sdk/decl`, including what the stubs answer when the service is absent.
- **Stories**: `tag_selector` (none, some and all states, 32 names, scrollbar) and the manager screens, in the design-system story host.
- **Device**: one scenario: tag a module in the menu, filter by it, restart, filter again. Run once at a milestone, with an estimate sent first.

## 7. Stock interop

Stock sound and kit tags stay stock's: their vocabularies are fixed per device in firmware (32 static names; DN2's set differs) and the library stores their masks. We neither read nor write them. Our vocabularies are ours and start empty except for the defaults modules declare. The two sets show in different places (stock managers, DIGIKIT menu), so there is no mixing.

## 8. Performance and size on device

- The mask is 4 bytes; a stored row is about 48 bytes with its id string (section 3); up to 32 names of 16 characters per vocabulary.
- Filtering is one AND per row; a menu of a few hundred modules filters in well under a millisecond.
- The service answers from memory; only a change writes the card.
- Service absent: no cost to the menu beyond the stub answers.

## 9. Phases and open questions

Phases:

1. **Service and data model**: the service, the file, the defaults in the manifest and `patchkit pack`, the imports and their unit and contract tests. Needs the optional-needs prerequisite (section 1) and the header-table field for defaults.
2. **`tag_selector` and the menu filter**: needs the design-system plan and the menu redesign (LEFT panel, `has_left` in the UI wrapper). Stories, then one device run.
3. **The tag manager tool**: depends on phases 1 and 2.
4. **Other subject kinds**: samples, projects, presets, LFO shapes; each kind adds an id scheme and a vocabulary, no new service surface.

Open questions:

- **A module's id changes** (renamed or moved): do its tags follow? One idea: the module declares `replaces = ["old/id"]` and the service moves the row. Not decided.
- **How subject kinds are named:** a fixed small list in the SDK (module, sample, project, preset, lfo-shape, ...) or free names registered by the modules that own the subjects. A fixed list is simpler; free names let a new kind appear without an SDK change.
- **Vocabulary per device or shared.** Stock's sets differ per device. The file format above does not assume either: the vocabulary sits under a vocabulary name, and one file or one per device both fit.
- **Tags and projects:** do a project's tags travel with its export and import, and how do they merge on another card.
- **The workbench (desktop and web):** editing the tags from the workbench, through the card file or the link.
- Where the file lives on the card (section 3).
- A default tag set for our own modules: who curates it.
