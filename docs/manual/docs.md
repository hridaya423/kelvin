# Project pages (Docs)

The **Docs** view shows the project's own documentation beside the schematic, board, 3D view and bill of materials. Open it with the **Docs** button in the title bar or `Alt+D` (`⌥D` on macOS). It needs an open project.

## Where the pages live

Kelvin keeps the pages as plain Markdown files in the project folder, in the layout that [mdBook](https://rust-lang.github.io/mdBook/) uses, so they read the same on a git server and can be built into a website:

```text
my_board/
├── README.md        presents the project on a git server, with a link to Doc/
├── book.toml        mdBook's settings
└── Doc/
    ├── SUMMARY.md   the index: which pages exist and in what order
    ├── README.md    the first page (Home)
    ├── assembly.md
    ├── power/
    │   ├── README.md      the page Power, which has subpages
    │   └── regulator.md
    └── img/
```

- **Home** is `Doc/README.md`. A git server shows it when you open the `Doc` folder, and mdBook makes it the start of the website.
- A page with subpages is the `README.md` of their folder, as in mdBook's own guide, so a git server shows it when you open the folder. A book that keeps such a page beside its folder (`power.md` and `power/`) works as well, and Kelvin leaves it so.
- The `README.md` next to the `.kicad_pro` file is not a page of the documentation. Kelvin shows it in Docs while the project has no `Doc` folder, and when a page links to it.
- **The index** is `Doc/SUMMARY.md` in mdBook's format: list items are numbered pages, an indented item is a page under the one above it, a `# Heading` between lists names a group, `---` draws a separator, a link before the first list or after the last one is a page without a number, and `[Title]()` with an empty link is a page that is not written yet.
- A Markdown file in `Doc/` that the index does not name shows under **Not in the index**. Open it and choose **Add to index** to list it.

## Reading

The **Pages** tab on the left lists Home, the index and the pages outside it. **On this page** below it lists the page's headings: choose one to scroll to it. The bar above the page shows where the page sits in the index and its file; **Back** (`⌘←` or `Alt+←`) returns to the page before. The names above the text, left and right, are the pages before and after this one in the index; they stay in place while you scroll.

A link to another page opens it. A link to a heading (`#name`) scrolls to it. A link to a design file with a reference, such as `[U3](../board.kicad_pcb#U3)`, opens the board or schematic with that part selected. In the schematic Kelvin goes to the sheet that holds the part. If the design has no such part, Kelvin says so and stays on the page. A web link opens in your browser. Images with a path in the project show in the page; Kelvin does not download images from the web.

A quote that starts with `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` or `[!CAUTION]` on its own line reads as a notice, with a title and a colour, as on GitHub and in mdBook:

```markdown
> [!WARNING]
> Mains voltage on J1.
```

A Markdown file (`.md`) chosen in the **Files** tab or in the project manager opens in Docs as well, wherever it is in the project folder. Its right-click menu still opens it in your text editor.

### Tasks

A list item that starts with `[ ]` is a task. Press its box to mark it as done, or as open again, without going into the editor; Kelvin changes only that mark in the file. With the keyboard, go to the box with `Tab` and press `Space`. This makes a page of tasks a to-do list that git keeps with the design.

```markdown
- [ ] Order the regulator
- [x] Check the footprint of J1
```

### Diagrams

A code block that starts with ` ```mermaid ` shows as a diagram. You write it as text, so git shows what changed, and an agent can write it too. GitHub and GitLab draw the same text; mdBook needs the `mdbook-mermaid` add-on.

````markdown
```mermaid
flowchart LR
    J1[Power in] --> U3[Regulator 5 V] --> U2[Logic]
```
````

**Diagram** in the bar adds one to start from. Kelvin draws flowcharts, sequence, state, class and entity diagrams, Gantt, pie, XY and quadrant charts, mind maps, timelines and more of [Mermaid](https://mermaid.js.org/). Text that it cannot read stays as a code block. A published website or PDF has the diagrams as pictures.

## Starting the documentation

**Create documentation** writes `Doc/README.md`, the index `Doc/SUMMARY.md` and `book.toml`, and a short `README.md` with a link to the documentation when the project has none. If the project has a `README.md` without such a link, Kelvin leaves it as it is and offers **Add the link**, which adds one line at its end.

## Going to another view

You can go to the schematic, the board or the bill of materials and come back: Docs opens on the page where you left it, still in the editor if you were writing, with **Back** as it was. A change of an agent that waits for you still waits. On the board and the schematic its bar has **Show page**, which brings you to it.

## Adding pages

- **+** at the top of the Pages tab adds a page at the end of the index.
- **+** on a page's row, **New Subpage...** in its right-click menu, or **New subpage** in the bottom bar for the open page, adds a page under it. The name goes in a field below that page.

Kelvin writes `Doc/<name>.md` (or `Doc/<parent>/<name>.md`) with the name as its title and adds the line to `Doc/SUMMARY.md`. With the first subpage of a page, that page moves from `Doc/<parent>.md` to `Doc/<parent>/README.md`, and the links to it follow. It stays there if it later has no subpages. File names are lower case, with `-` for spaces and accents removed, so they match on every system.
- A page that the index names but that has no file yet shows in grey. Open it and choose **Create page**.

Kelvin never replaces a file that exists.

## Ordering pages

Drag a page in the Pages tab. Its subpages go with it.

- Drop it between two pages, where the line shows, to put it there.
- Drop it on a page, which gets a frame, to make it a subpage of that page.
- Below the last subpage of a page, move the pointer to the left to leave that level; the line shows the level.
- Drag a page from **Not in the index** into the list to add it to the index at that place.
- `Esc` cancels the drag.

The right-click menu of a page has the same moves, and for the open page there are keys: `Alt+Up` and `Alt+Down` move it among the pages of its level, `Alt+Shift+Right` puts it under the page above, and `Alt+Shift+Left` takes it out one level.

Only the numbered pages move. A page that changes its parent goes to the folder where a new subpage would be, so `Doc/tests.md` becomes `Doc/power/tests.md` under Power. The folder of its own subpages goes with it, and Kelvin corrects the links to and from the moved pages, as it does for a rename. A page that only changes its place in its level keeps its file where it is. If a file with that name is already there, nothing moves and Kelvin says so.

## Deleting a page

**Delete Page...** in the right-click menu of a page deletes its file and its line in the index. Kelvin first says which pages link to it, because it leaves those links as they are. A page with subpages stays until you move or delete them, and Home cannot be deleted. The first page then has a line with **Bring back**, which restores the file and its place. It is there until you close the project; after that, only your version control has the page.

## Editing a page

The bar at the bottom of the page is the one of the board and the schematic: **Edit**, **New page** and the agent while you read, and the formats while you write. **Edit**, or `⌘E` (`Ctrl+E` on Windows and Linux), opens the page's Markdown. In a wide window the source is on the left and the page as it will read is on the right, updated as you type; in a narrow one the source takes the whole width and **Done** shows the page.

- The bar formats the selection or the lines under the caret: heading (press again for a smaller one, a third time to remove it), bold (`⌘B`), italic (`⌘I`), code, bulleted, numbered and task lists, quote, link, a link to a part, a table and a diagram. In a narrow window the last ones are under **More formats**. Pressing a list or quote button again on lines that have it removes it.
- **Link to a part** turns the selected reference (for example `U3`) into `[U3](../board.kicad_pcb#U3)`, a link that selects the part on the board.
- `⌘Z` and `⇧⌘Z` undo and redo in the source.
- `⌘S` writes the page and stays in the editor. The line at the top says **Unsaved changes** until it is written.
- Once you changed something, the bar has two ways out in place of **Done**. **Save** writes the page and shows it. **Discard** shows it as it was when you pressed **Edit**, also if you used `⌘S` in between; the page then offers **Bring back** until you edit again or go to another page, in case you want the text after all.
- `Esc` leaves the editor. With unsaved changes it asks whether to save or discard them.
- Going to another page, leaving Docs, closing the project and quitting Kelvin save the page first, so no text is lost by accident. After another view, **Discard** still works.
- If the file changed on disk after you opened it (another editor, a `git pull`), Kelvin does not write over it. It says so above the source and offers **Load the file**, which drops your changes, or **Keep my version**, which replaces the file.

## Asking an agent

`Ctrl+J` (`⌘J`), or the agent button at the right end of the bar, opens the agent bar of the board and the schematic here too, with the same choice of agent, model, mode and **Chat sidebar** (see [AI](ai.md)). The agent learns which page is open and which text you have selected in the editor. Kelvin saves the page before it sends your request, so the agent reads what you see.

- In a project without documentation, Kelvin first offers to create it (see **Starting the documentation**), so the agent adds pages to a complete book. **Only Ask** sends your question and creates nothing.
- The agent knows how the pages, their folders, the index and the pictures are laid out, and takes names and values from the design. If you ask it to document the board and name no structure, it uses a first page, power, connectors, assembly, tests and the bill of materials.
- The agent can also add a page or a subpage, move, rename and delete pages. The index, the folders and the links follow as when you do it yourself. The page shows what would happen, for example "Move Tests under Assembly" with its new file and the number of pages whose links change, and one **Accept** does all of it.
- When the agent wants to change a page, the page shows the change in place: what goes is marked **Removed**, what comes is marked **Added**. **Accept** writes the page and **Reject** leaves it as it was. Each page is reviewed on its own.
- After you accept, a line on the page offers **Undo**, which puts the old text back, and **Keep**, which hides the line. Undo refuses if the page changed again since. The line is there until you choose or close the project.
- This review covers the pages in `Doc/`, the index and the project's `README.md`, in the modes **Review** and **Auto-apply**, also for an agent that you start outside Kelvin and when Docs is closed. In **Trusted** the agent works without asking, and there is no **Undo** for it, with one exception: Kelvin asks before it deletes a page in every mode.
- If the page changed on disk while the proposal waited, Kelvin writes nothing and says so.

## Renaming a page

The pencil beside the file name in the bar renames the open page; type the new name and press Enter (`Esc` cancels). Kelvin renames the file, or the folder of a page with subpages, changes its line in `Doc/SUMMARY.md` and its `#` title when that matched the old name, and rewrites every link to the page or its subpages in the pages in `Doc/` and in the project's `README.md`, keeping each link's `#heading`. Links that do not point to the moved pages are left exactly as they were. Rename refuses when a file or folder with the new name exists. Home is not renamed from Docs, as mdBook and git servers look for the name `README.md`; its title in the index is yours to change.

## Publishing

**Publish** in the bar writes the pages, in the order of the index. Choose the format, the sections and the files:

- **Format**: a PDF or a website, as below.
- **Sections**: each page of the first level, with its subpages, is a section. All of them are ticked at first. Right-click such a page in the list and choose **Publish This Section...** to start with that one alone.
- **Files**: **All in one** writes one document. **One for each section** writes each section as a book of its own, such as `<project> - User manual.pdf`: its title is on the cover with the title of Home under it, its pages are numbered from 1, and it has its own list of contents when it has more than two pages. So one project can hold the design notes, the assembly guide and the user manual, and hand over each of them alone.
- **Accent color**: the color of the title and the line on the cover, the numbers, the links and the ticked tasks. Pick one, or write the code of your own, such as `#2E7D4F`. A color that is too light to read on white is darkened for the text. Notices keep their own colors. Kelvin remembers the color in `.kelvin/docs.json` of the project.

When a page that you publish links to a page that you leave out, the dialog names both before you publish, and the link becomes plain text. Read those lines before you send a document to somebody who must not see the rest.

- **Website** asks for a folder. An empty folder, or one with a site that Kelvin made, gets the site itself; any other folder gets it in a new `<project>-docs` folder, so nothing of yours is covered. A section on its own always gets a new folder with its name. When Kelvin writes a site again, it removes the old pages that are no longer in it; pictures that it copied before stay. Open `index.html` in a browser or put the folder on any web server. Images and files that the pages link to are copied beside them.
- **PDF** writes an A4 document to hand over: a cover, a list of contents with bookmarks, and the pages in the order of the index, with their numbers, tables, notices, code, pictures and diagrams. The links between pages and to headings work in it, and its text can be searched and copied. It leaves out the pages under **Not in the index**, so notes for yourself can stay there.

The cover shows the title of Home, or of the section, and the revision, date and company of the title block of the board, or of the first sheet. To add a picture and a logo, save them as `Doc/img/cover.png` and `Doc/img/logo.png` (or `.jpg`): the logo goes at the top right and the picture in the middle. A 3D picture of the board makes a good cover, and the agent can make one. The text under a picture in the PDF is the text in its `![...]`.

A link to a part, such as `[U3](../board.kicad_pcb#U3)`, or to a Markdown file that is not one of the pages, shows as text in both, as there is no design to open. Notices keep their titles in both.

### With mdBook

[mdBook](https://rust-lang.github.io/mdBook/) builds the same pages without Kelvin, for example on a git server after each push: run `mdbook build` in the project folder. The `book.toml` that Kelvin writes turns off the step of mdBook that renames each `README.md` to `index.html`, because the links to those pages would then lead nowhere; if you have a `book.toml` of your own, add its `[build]` and `[preprocessor.links]` lines:

```toml
[build]
use-default-preprocessors = false

[preprocessor.links]
```

mdBook writes the website to `book/`, which you can add to `.gitignore`. It takes only the files inside `Doc/`, so keep the images of the pages there, and it leaves out the pages that the index does not name.
