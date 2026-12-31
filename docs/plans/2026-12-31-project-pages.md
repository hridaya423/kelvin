# Project pages (Docs)

The Docs view shows and edits the documentation of a project beside its schematic, board, 3D view and BOM. Branch: `docs-module`.

## Decisions

- The owner of the branch, 2026-12-30: `README.md` is the home page, so the project reads well on a git server. The other pages live in `Doc/`. The layout is mdBook's, with `Doc/SUMMARY.md` as the index.
- 2026-12-31: mdBook stays the format after a comparison with MkDocs with Material, Zensical, Docusaurus and Sphinx. The index is Markdown, which people, git and agents read and edit without a second syntax. Kelvin edits and publishes by itself, so no tool has to be installed. A change of format later costs the index only: the pages are plain Markdown.
- Nothing is hidden: the tree, the order and the titles come from the files.

## Done

- The view (`Alt+D`), the index, headings, links between pages and to parts of the design.
- New page, edit with preview, save without covering a newer file, rename with its links.
- Order of the pages: arrows on the selected row, `Alt+Up`, `Alt+Down` (`project/book_reorder.rs`).
- Publish as a website or a PDF (`project/book_publish/`).

## Next, for the first version

1. Notices (`> [!WARNING]`) in the view itself; the published forms have them.
2. `book.toml`, offered and never forced, so `mdbook build` works on the folder. The README is outside `Doc/`: decide how it enters that book.
3. Site pages of the manual, a check on Windows and Linux, and the pull request.

## Later

- Search in the pages. Insert an image by paste or drop. Delete a page with its line in the index.
- `kelvin docs` for the command line and the agents: list, read, write and publish pages; `llms.txt` with the site.
- Live blocks from the design: a BOM table, a view of the board, a list of variants.
- A text font for the PDF in place of KiCad's stroke font. An index file for MkDocs or Zensical, if somebody asks.
