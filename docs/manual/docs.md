# Project pages (Docs)

The **Docs** view shows the project's own documentation beside the schematic, board, 3D view and bill of materials. Open it with the **Docs** button in the title bar or `Alt+D` (`⌥D` on macOS). It needs an open project.

## Where the pages live

Kelvin keeps the pages as plain Markdown files in the project folder, in the layout that [mdBook](https://rust-lang.github.io/mdBook/) uses, so they read the same on a git server and can be built into a website:

```text
my_board/
├── README.md        the first page (Home)
└── Doc/
    ├── SUMMARY.md   the index: which pages exist and in what order
    ├── power.md
    └── power/
        └── regulator.md
```

- **Home** is the `README.md` next to the `.kicad_pro` file, the same page a git server shows first.
- **The index** is `Doc/SUMMARY.md` in mdBook's format: list items are numbered pages, an indented item is a page under the one above it, a `# Heading` between lists names a group, `---` draws a separator, a link before the first list or after the last one is a page without a number, and `[Title]()` with an empty link is a page that is not written yet.
- A Markdown file in `Doc/` that the index does not name shows under **Not in the index**. Open it and choose **Add to index** to list it.

## Reading

The **Pages** tab on the left lists Home, the index and the pages outside it. **On this page** below it lists the page's headings: choose one to scroll to it. The bar above the page shows where the page sits in the index and its file; **Back** (`⌘←` or `Alt+←`) returns to the page before. **Previous** and **Next** at the end of a page follow the index.

A link to another page opens it. A link to a heading (`#name`) scrolls to it. A link to a design file with a reference, such as `[U3](board.kicad_pcb#U3)`, opens the board or schematic with that part selected. A web link opens in your browser. Images with a path in the project show in the page; Kelvin does not download images from the web.

## Adding pages

- **New page** in the bar, or **+** in the Pages tab, asks for a name. The page goes at the end of the index, or under the open page when it is in `Doc/`. Kelvin writes `Doc/<name>.md` (or `Doc/<parent>/<name>.md`) with the name as its title and adds the line to `Doc/SUMMARY.md`, leaving every other line as it was. File names are lower case, with `-` for spaces and accents removed, so they match on every system.
- A page that the index names but that has no file yet shows in grey. Open it and choose **Create page**.
- A project without a `README.md` offers **Create README.md**.

Kelvin never replaces a file that exists.
