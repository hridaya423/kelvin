# Project pages (Docs)

The Docs view shows and edits the documentation of a project beside its schematic, board, 3D view and BOM. Branch: `docs-module`.

## Decisions

- The owner of the branch, 2026-12-31, in place of the decision of 2026-12-30 that the project's `README.md` is the home page: the whole book is in `Doc/`, with `Doc/README.md` as its first page and `Doc/SUMMARY.md` as the index. The project's `README.md` links to it. The book is then a plain mdBook book, and `mdbook build` 0.5.4 builds it with its home page and images.
- The owner, 2026-12-31: a page with subpages is the `README.md` of their folder, as in mdBook's guide, so it reads well on a git server. It moves there with its first subpage and stays. The other form (`power.md` beside `power/`) is read and left as it is.
- Kelvin writes `book.toml` when it creates the documentation. It turns off mdBook's index step: with it, mdBook 0.5.4 writes `README.md` as `index.html` but leaves the links at `README.html`. It changes the project's own `README.md` only when asked.
- 2026-12-31: mdBook stays the format after a comparison with MkDocs with Material, Zensical, Docusaurus and Sphinx. The index is Markdown, which people, git and agents read and edit without a second syntax. Kelvin edits and publishes by itself, so no tool has to be installed. A change of format later costs the index only: the pages are plain Markdown.
- Nothing is hidden: the tree, the order and the titles come from the files.

## Done

- The view (`Alt+D`), the index, headings, links between pages and to parts of the design.
- New page, edit with preview, save without covering a newer file, rename with its links.
- Order and level of the pages: drag in the list, right-click menu, keys; a page that changes its parent moves to the folder of that parent, with its links corrected (`project/book_reorder.rs`, `docs/tree.rs`). A subpage from the row of its parent.
- Create the documentation: first page, index, `book.toml`, link from the project's README (`project/book_start.rs`).
- Notices (`> [!WARNING]`) in the view, as in the published forms (`vendor/rune-kit`, see its `KELVIN-CHANGES.md`).
- Markdown files of the project open in Docs from the file tree.
- One bar at the bottom, as on the board: Edit or Done, the formats, a new page, the agent (`docs/strip.rs`).
- The agent bar and the chat in Docs. A script of an agent waits for the person before `kelvin.write` changes a page (`Session::review_pages`); the page shows the change by blocks (`project/book_changes.rs`, `docs/agent.rs`).
- Mermaid diagrams in the view, the chats and the published forms (`rune-mermaid`, of the Rune repository that Kelvin uses; `docs/diagrams.rs` paints them for the files).
- `kelvin.pages` for agents: list, create, move, rename and delete, each with a preview, a review in the app and an undo that restores every file (`project/book_edit.rs`, `plugins/src/pages.rs`). Delete in the list for the person (`docs/erase.rs`).
- Tasks are ticked on the page, without the editor.
- Publish as a website or a PDF (`project/book_publish/`).
- Publish chosen sections, in one file or as one book each, with the links to left-out pages named first (`book_publish/volumes.rs`, `docs/publish.rs`). The choice is made when publishing: the pages carry no mark for it, so the index stays plain mdBook.

## Next, for the first version

1. Site pages of the manual, a check on Windows and Linux, and the pull request.

## Later

- Search in the pages. Insert an image by paste or drop.
- `kelvin docs` for the command line: list, read, write and publish pages; `llms.txt` with the site.
- Live blocks from the design: a BOM table, a view of the board, a list of variants.
- A text font for the PDF in place of KiCad's stroke font. An index file for MkDocs or Zensical, if somebody asks.
