# sdkdocs

Documentation of the SDK's public C headers (`sdk/include/dk/**/*.h`, hand-written, and generated under `dk/shared` and `dk/<surface>/gen`), built from their comments. It
parses with `web-tree-sitter` and the `tree-sitter-c` grammar (WASM: no clang, doxygen or compiler needed, so it runs in CI) and reads Doxygen
blocks with `comment-parser`.

```sh
mise run sdk:docs                 # writes dist/sdk-docs/ (ignored, never committed)
mise run sdk:docs:check           # lists undocumented symbols and @param mismatches
node packages/sdkdocs/cli/sdkdocs.mjs --include DIR --out DIR   # other header root; --out must be inside out/ or dist/
```

Output in `dist/sdk-docs/`:

- `dk/<folder>/<header>.md`: one page per header. In order: front matter (`title`, `header`, `symbols`, `area`, `tier`, `order`, `kind`), a breadcrumb, the name
  (`title_bar.h` is "Title bar"; two headers have a name of their own, `src/readable-name.ts`), the summary line (the whole first sentence of the file comment when the text starts with it; none when that sentence is over 200 characters), the `#include` line, the first picture, the description, "Examples", "Functions", "Types" and "Test picture".
- `index.md` (root) and `dk/<folder>/index.md`: galleries of the pages and subfolders (see below). `dk/ui` comes first, then the folders by menu group (`src/folder-tree.ts`).
- The menu groups are one table, folder to group, in `src/folder-groups.ts` (the design system is the first group); a folder that is not in it goes to the last group, "Other". The same file says where pages are shown: the pages of a `gen` folder stand after the hand-written pages of the folder above it, and `dk/design` is part of the design system. The `gen` and `dk/design` index pages keep their URL and are not listed.
- `llms.txt`: the pages with a one-line summary each, as llmstxt.org describes. `llms-full.txt`: every page's body in one file, with names left plain
  (no links, no breadcrumb), because relative links cannot resolve inside one file.

Front matter on every page places it in the site's menu (`group` is the area's menu group, `generated` marks a generated page, `hidden` an index that is not listed): `title` (the readable name of the header or folder, `src/readable-name.ts`; `dk/ui` is "Design system" and `gen` is "Generated"; a `gen/imports.h` page is named after its folder, "Machines functions"); `area` (the first folder under `dk/`: `platform`, `core`, `shared`; `dk` for the headers directly
in it); `tier` (the folder under the area, when there is one: `ui/gen` is area `ui`, tier `gen`); `order` (a folder index: the folder's place in that order; a
header: its place in its folder; the root page: 0); `kind` (`header`, `index` for a folder index, `overview` for the root page). The root page has no area. `llms.txt` and `llms-full.txt` carry none.

Pages are built as mdast trees and written with `remark-stringify`, so escaping is the library's. An anchor is the heading's slug from `github-slugger`
(what GitHub and rehype-slug produce): a function, struct, enum or typedef is `#dk_canvas`; an enum value links to its enum's heading, and members have no
anchor of their own.

Cross-links: a known SDK name links to its page and anchor with a relative path (`../platform/canvas.md#dk_canvas`) in descriptions (a `dk_`/`DK_` word or a
backticked name), in parameter, member and return text, and in `@see` (shown as a "See also" list). A signature sits in a code block, which cannot hold
links, so the SDK types it mentions are linked on a `Types:` line under it. A symbol never links to itself, `@code` blocks and unknown names stay as written.

Screenshots: a header page shows the stories (`packages/dkstories`) that the name rule gives it (`src/header-stories.ts`), from the story manifest (`dist/stories/manifest.json`, the
`@digi/dkstories:manifest` target; the `docs` target depends on it). A component header (`dk/ui/<tier>/<component>.h`) takes its component's stories. Another header takes the
scenario stories of the story file with its name (`chooser.c` for `chooser.h` and `chooser_view.h`) and the stories named `<folder>-<header>-...`. A header with none of these takes the scenario stories of the headers that its shared source `sdk/src/<folder>/<header>.c` includes (`dk/sample/picker.h` shows the chooser). The page shows the showcase story
(else a `-start` story) under the include line, then "Examples" with the others, each with its caption, and the contract story last under "Test picture". A Doxygen
`@image html <story-name> "caption"` in a header comment places that story's image after the comment's text instead (the story then leaves the examples; a name the manifest does not
have fails the run). Images are the goldens scaled 2x with nearest-neighbour sampling (`@napi-rs/canvas`), a page story cut to the manifest's `page` box, into `assets/<story>.png`; the devices' goldens are compared byte for byte,
and when they differ the page shows one image per device side by side (`assets/<story>-<device>.png`; the first device of devices/*.toml is the default). `llms-full.txt` has the
captions as text, no images.

Overviews (`index.md`) are galleries: one item per subfolder and page, with the first example picture, the linked name and the one-line summary. The summary of a header is the first
sentence of its file comment without parentheticals, up to the first colon or semicolon. A subfolder card counts its pages ("19 components", "14 widgets", else "pages"). A `<dk/...h>` in any description becomes a link when that header has a page, else code.

The run checks every generated relative link with `remark-validate-links` (images included) through `unified-engine` (which makes it check headings in other files) and exits
non-zero on a broken one; it prints the page, cross-link and broken-link counts.

The run writes into a temporary folder beside the output (`.sdk-docs.tmp-<pid>-<id>`), checks the links there and renames it into place
(`src/replace-folder.ts`). A run that fails leaves the old docs as they were. Runs at once each move a complete folder in. A killed run can leave its
temporary folder; the next successful run removes it.

## What it reads

Everything about C comes from the tree-sitter tree and everything about doc comment tags from `comment-parser`: do not add text parsing of C.

- Declarations: functions (prototypes and `static inline` definitions), structs with their members (function-pointer members such as
  `dk_canvas`'s calls included), enums with their members, and typedefs. `#define` constants, function-like macros, `extern`/`static const` data and the `#else`/`#elif` branch of an `#if` are not read; the run counts them as skipped.
- Comments: a `/** ... */` (or `/*! ... */`) block is read for the description and `@param`, `@return`, `@since`, `@note`, `@code`/`@endcode` and
  `@brief`. A plain `/* ... */` comment is the description with no tags (most headers today). A comment documents the declaration on the next line,
  or the one that ends on the row where the comment starts (`/* ... */` after an enum value or a member).
- The file comment at the top of a header is the page's introduction; its first sentence, without the `<path>:` lead, is the summary in `llms.txt`.

## Check mode

`--check` counts the public symbols (members and enum values included), lists those without a doc comment, and lists each `@param` name that is not
a parameter of the function it documents. It also prints what was skipped and each header with parse errors. It also lists each published text that breaks a writing rule ("Writing doc comments"). It exits non-zero on `@param` mismatches, text faults and parse errors. A missing doc fails the check in every header (`ENFORCED_DOC_PATHS` in `src/check-docs.ts`). `EXEMPT_DOC_PATHS` lists headers still to document; it is empty. A generated header gets its comments from `sdk/decl`.

## Writing doc comments

Write in Simplified Technical English (ASD-STE100 style). A reader of the site must understand each sentence on the first read.

- Write short sentences: at most 20 words for an instruction, at most 25 for a description. One instruction in each sentence.
- Use the active voice and the present tense: "The call returns 0", not "0 will be returned".
- Use plain, approved words. Use one word for one meaning: do not call the same thing a box, a cell and a frame.
- Say what a function does, what each parameter means, and what it returns.
- Say what the function refuses and how: it logs, it returns a code, or it draws nothing.
- Say who owns the memory: who allocates it, who frees it, and how long a pointer stays valid.
- Write no jargon, no filler, no marketing words (never "simply", "just", "easily", "robust", "seamless", "leverage"), and no hedging ("should", "may", "usually").
- Use `@param name text`, `@return text` and `@see name` as above. Document every enum value and struct member.

`sdk:docs:check` fails when a published text has a sentence of more than 25 words. Code in backticks and list items count as text.
It also fails on an internal note: "finding NNN", "hand-written", "Generated by", a PR number, or a path under `docs/`, `tools/`,
`runtime/`, `packages/` or `sdk/src/`. Put such a note in a plain comment before the first `#include`.

Before and after, from `dk/ui/layout/align.h` and `dk/platform/canvas.h`:

```c
/* Before */
 * A box of `w` x `h` pixels placed at an anchor of `box`. The size is kept as given (it is not cut to `box`: a child larger than `box` hangs out and is cut by `box` when
 * drawn); a size below 0 counts as 0. Centring rounds as `dk_align_half`.
/* After */
 * Returns a box of `w` x `h` pixels at an anchor of `box`. The size is not cut to `box`.
 * A child that is larger than `box` hangs out, and `box` cuts it when it is drawn. A size below 0 counts as 0.
 * Centring rounds as `dk_align_half` does.

/* Before */
/* Width in pixels of `text` drawn with `font`; 0 for NULL. */
/* After */
/** Returns the width in pixels of `text` drawn in `font`. Returns 0 for NULL. */
```

## Layout

One file per concept in `src/`: `c-parser.ts` (the parser), `declarator.ts` (names and parameters from declarators), `comment-attach.ts` (which
comment belongs to which declaration), `doc-comment-parse.ts`, `extract-header.ts` (a header to a `HeaderDoc`), one symbol type per kind
(`function-symbol.ts`, `struct-symbol.ts`, `enum-symbol.ts`, `typedef-symbol.ts`, with `member-symbol.ts` and `enumerator-symbol.ts`),
`markdown-page.ts` (a page as mdast), `header-stories.ts` (the name rule), `folder-tree.ts` (folders and their order), `readable-name.ts`, `format-signature.ts` (one parameter per line, from the parts of the parse tree), `c-includes.ts`, `linker.ts` (names to links), `symbol-index.ts` (name to page and slug), `page-layout.ts`, `page-folder.ts`, `site-index.ts`,
`render-site.ts`, `replace-folder.ts`, `check-links.ts`, `llms-index.ts`, `check-docs.ts`. Tests: `mise run test:changed`, or `pnpm exec vitest run --config vitest.host.config.ts --project sdkdocs`.

## On the site

The docs section of `apps/web` (`/docs/`) is [Starlight](https://starlight.astro.build), extended only at its documented points: component overrides
(`apps/web/src/docs/starlight/`), `customCss` (the site's token files and `src/docs/starlight.css`) and the config in `apps/web/astro.config.mjs`.
`starlight.css` holds only what Starlight has no setting for, each block with its reason. The selectors that depend on the markup Starlight writes are
listed in `src/docs/starlight-selectors.mjs`, and the site build fails when one is no longer in `starlight.css` or matches nothing on a built page.

`apps/web/package.json` names `@astrojs/mdx` (8.1.1) only to hold the version Starlight takes, because 8.2 needs astro 7.5; drop it when astro is 7.5 or newer.

The SDK pages here are Starlight's `docs` content collection (`src/content.config.ts`): a glob loader reads `SDK_DOCS_DIR` (`dist/sdk-docs`), and the web
`build`, `dev` and `check` targets depend on `@digi/sdkdocs:docs`. A page is at `docs/sdk/<path>.h/` (a folder index at `docs/sdk/<folder>/`; the root page
at `docs/sdk/`). One mdast plugin (`src/docs/remark-sdk-links.mjs`) turns the relative `.md` links into routes and drops the page's title and breadcrumb
lines, which Starlight and the menu give. The menu is built from the front matter (`src/docs/sidebar.ts`). Search is Starlight's Pagefind dialog
(Ctrl K or ⌘K).

A page written by hand is outside that collection. To add one:

1. Write `apps/web/src/pages/docs/<name>.md` with this front matter (`index.md` beside it, the `/docs/` start page, is one):

   ```yaml
   layout: ../../layouts/StarlightMarkdown.astro
   title: Guides
   ```

2. Add `{ label: 'Guides', link: '/docs/<name>/' }` to the menu in `apps/web/src/docs/sidebar.ts`.

To see the docs, from a clean checkout:

```sh
mise run sdk:docs:view                        # regenerates the pages and opens the site dev server at /docs/sdk/; no search
mise run sdk:docs:preview                     # builds the whole site and serves it: search works here
mise run sdk:docs:preview -- --port 4500      # either task takes another port
```

Each prints the address it serves (`http://localhost:4321/` by default) and runs until you stop it.
