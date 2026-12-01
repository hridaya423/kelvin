# KiCad user pains, 2023 to 2026

Agent P2 of the polish phase wrote this research note on 2026-12-01. It answers one question: what do users of KiCad 7, 8, 9 and 10 find hard, slow, confusing or unpleasant? Kelvin has KiCad's features, so each pain here is a candidate for the polish list.

## Method and limits

- Sources: the KiCad forum (forum.kicad.info), the KiCad GitLab issue tracker, Hacker News, the EEVblog forum, Hackaday, and the sites of other EDA tools.
- I read 41 forum threads, 9 Hacker News threads and 2 EEVblog threads. Through the public GitLab API, I listed the 400 most up-voted open and closed GitLab issues, searched them by topic, and read about 35 issue descriptions.
- A "source" is one thread, one issue, or one article. Several posts in one thread count as one source. A GitLab issue counts as one source, and its up-votes are given beside it.
- Every quote is copied from the page. Spelling mistakes in quotes are the users' own.
- Reddit was not reachable: the search tool refuses the reddit.com domain. So r/KiCad and r/PrintedCircuitBoard are missing from this note.
- The EEVblog "KiCad gripes list" and "Kicad - GUI is Horrific!" threads date from 2015 to 2018. I used them for nothing below. The 2024 EEVblog thread on PCB layout is used.
- A few sources date from 2020 to 2022. Each one is marked "old".
- A closed GitLab issue is not always a solved pain. Several closed issues were closed by a feature that users still find hard. The text says so where it matters.

## Part 1: the 30 most repeated pains

The list is ranked by the number of separate sources. Ties are ranked by GitLab up-votes. Each entry gives: the pain, the part of the workflow, the number of sources, two URLs, one quote, and what users want instead.

### 1. Library management is the hardest part of KiCad

- Pain: Symbols, footprints and 3D models live in three places, with library tables, path variables and per-computer settings that users must manage by hand.
- Workflow part: libraries.
- Sources: 9. Forum 55204 (2024), forum 68747 (2026), forum 60666 (2025), HN 34769574 (two users, 2023), HN 37694414 (2023), Hackaday LibrePCB review comments (2023), GitLab #6917 (33 up-votes), GitLab #3792 (7 up-votes), GitLab #23089 (9 up-votes).
- URLs: https://forum.kicad.info/t/55204/22 and https://news.ycombinator.com/item?id=34775510
- Quote: "Library management is the most difficult part of learning KiCad." (eelik, KiCad forum, 2024-10-06)
- Second quote: "Managing the files and folders and paths in KiCad should be considered a war-crime." (myself248, Hacker News, 2023-02-13)
- What users want: one place for a part, like Horizon EDA's pool or LibrePCB's library manager. One user wants a new part entered once, with symbol, footprint and 3D model together (forum 68747, post 66).

### 2. No "device" or orderable-part concept

- Pain: KiCad has no object that ties one symbol to several footprints, manufacturer part numbers and purchasing data, so users copy the same symbol for each variant.
- Workflow part: libraries, footprint assignment, BOM.
- Sources: 8. Forum 68747 (posts 40, 56, 74, 137, 157; 2026), forum 53170 (2024), forum 45303 "BOM frustrations" (2023), forum 59710 (2025), Horizon EDA design rationale, GitLab #12521 (25 up-votes), GitLab #17450, GitLab #16703 (31 up-votes).
- URLs: https://forum.kicad.info/t/68747/137 and https://gitlab.com/kicad/code/kicad/-/issues/12521
- Quote: "Not having a Device manager is awkward, editing Parts inside a schematic is clumsy, and lacks global effectiveness." (CSV-2024, KiCad forum, 2026-05-31)
- What users want: one symbol with selectable footprints and attributes, as in Eagle devices or Altium. Horizon EDA's author names this gap as a main reason for the new tool: "the library lacking a concept of orderable parts without duplicating the symbol for each part".

### 3. Moving a schematic symbol disconnects its wires

- Pain: Schematic connections are graphical, so a move (M) or a library change leaves wires behind or makes new, unwanted connections.
- Workflow part: wiring, symbol placement.
- Sources: 7. HN 47453976 (2026), forum 55598 (2024), forum 39271 (started 2022-12-30, ran into 2023), forum 68857 (2026), GitLab #16834 (19 up-votes), GitLab #15394 (19 up-votes), Horizon EDA design rationale.
- URLs: https://news.ycombinator.com/item?id=47459730 and https://forum.kicad.info/t/55598
- Quote: "I'll reconsider when you can drag components in the schematic editor without instantly disconnecting all the wires." (IshKebab, Hacker News, 2026-03-20)
- What users want: wires that stay attached to pins, as in Eagle, Horizon EDA and LibrePCB. GitLab #16834 asks for the opposite control too: an option to turn automatic connection off. Note: KiCad 10 now draws red lines when a move breaks a connection. Some users dislike that warning (forum 68857: "An incredibly annoying feature!").

### 4. Features are hidden in right-click menus, flyouts and long presses

- Pain: Many tools exist only in the context menu or behind a long press on a toolbar button, so users do not find them.
- Workflow part: general UI.
- Sources: 7. Forum 55204 (2024), forum 70911 (2026), forum 68398 (2026), forum 58364 (2025), forum 58170 (2025), forum 58780 (2025), GitLab #5644 (20 up-votes).
- URLs: https://forum.kicad.info/t/70911/24 and https://forum.kicad.info/t/55204
- Quote: "The over reliance on having tools that are only available in the RMB menu does make the software very hard to discover." (joojala, KiCad forum, 2026-08-05)
- What users want: the action also in the main menu, a short long-press with large tooltips (like GIMP), a search box in the toolbar (like Onshape), and a toolbar button for snapping options (GitLab #5644). Forum 55204 counts more than 50 entries in one context menu.

### 5. Modal dialogs block every KiCad window

- Pain: An open dialog in one editor blocks pan, zoom and input in all KiCad windows, and the blocking dialog can hide behind other windows.
- Workflow part: general UI (dialogs).
- Sources: 7. Forum 67779 (2026), forum 58170 (2025), GitLab #3765 (11 up-votes), GitLab #2141 (9 up-votes), GitLab #6185, GitLab #10572, GitLab #17460.
- URLs: https://forum.kicad.info/t/67779 and https://gitlab.com/kicad/code/kicad/-/issues/3765
- Quote: "I quite often find the blocking behavior of windows in KiCad annoying." (paulvdh, KiCad forum, 2026-03-21)
- What users want: non-modal panels, as the Properties panel already is. One user often thought that KiCad had frozen, because a hidden dialog blocked it (jmk, forum 58170, post 25).

### 6. The interactive router has known limits

- Pain: The router breaks differential pairs while shoving, cannot start a thick trace from the side of a pad, cannot route a bus of parallel traces, and cannot drag a differential pair.
- Workflow part: routing.
- Sources: 7. GitLab #8027 (60 up-votes), GitLab #2186 (57 up-votes), GitLab #2005 (47 up-votes), forum 68747 post 13 (2026), forum 47806 (2024), EEVblog 2024 layout thread, HN 37800572 (2023).
- URLs: https://gitlab.com/kicad/code/kicad/-/issues/8027 and https://forum.kicad.info/t/68747/13
- Quote: "I would love the KiCad router to stop breaking differential pairs while shoving" (twl, KiCad forum, 2026-04-30)
- What users want: multi-trace routing and stackup-aware routing as in Altium (HN 37800572). Note: users also praise this router (see Part 2).

### 7. Single-key hotkeys cause silent damage, and some hotkeys stop working

- Pain: Some defaults are dangerous: "N" cycles the schematic grid next to "M" (move) with no feedback; Shift hotkeys were hard to use in KiCad 8; some hotkeys stop working.
- Workflow part: general UI (shortcuts).
- Sources: 6. Forum 42372 (2023, 65 posts), forum 50572 (2024), forum 67751 post 81 (2026), GitLab #21124 (8 up-votes), GitLab #5333 (13 up-votes, old: 2020), forum thread "Hotkeys using the shift key are almost unusable with KiCAD 8" (2024; I saw only its title in search results).
- URLs: https://forum.kicad.info/t/42372 and https://gitlab.com/kicad/code/kicad/-/issues/21124
- Quote: "Seriously, this is the worst shortcut for this action, ever." (leoheck, KiCad forum, 2023-05-11)
- What users want: no silent single-key actions next to frequent keys; a log of recent keypresses (forum 42372, post 45); menu accelerator keys as in Altium (forum 50572, post 7); a command palette (GitLab #7390, 16 up-votes).

### 8. Library and symbol-chooser loading is slow

- Pain: The symbol chooser and library tables take seconds to over a minute to open, and newer versions preload libraries into memory.
- Workflow part: libraries, symbol placement (performance).
- Sources: 6. Forum 57136 post 115 (2025), forum 67751 (posts 44 to 57, 2026), forum 54699 (2024), GitLab #23267, GitLab #23509, GitLab #6917 (33 up-votes).
- URLs: https://forum.kicad.info/t/57136/115 and https://gitlab.com/kicad/code/kicad/-/issues/23267
- Quote: "opening the Add Symbol dialog for an empty schematic took 1 minute 20 seconds!" (eelik, KiCad forum, 2025-01-06, on a 9.0 release candidate)
- What users want: an option to skip library preloading (forum 67751, post 46); packed, compressed libraries (GitLab #6917). GitLab #23267 (2026) reports more than 5 seconds for each open of the chooser, also with all libraries off.

### 9. Each major release breaks something that worked

- Pain: Users fear upgrades because new versions bring regressions, changed behaviour and broken plugins, so many stay one or more versions behind.
- Workflow part: general (stability, upgrades).
- Sources: 6. Forum 67751 "What is preventing you from upgrading to KiCad V10?" (2026, 127 posts), forum 68747 posts 10 and 33 (2026), forum 47806 (2024), forum 42372 post 17 (2023), HN 34769574 (2023), CNX Software KiCad 10 article (2026, cites a user on X; I saw this only in a search summary).
- URLs: https://forum.kicad.info/t/67751 and https://forum.kicad.info/t/68747/10
- Quote: "To me, bug fixes are more important than new features, but it seems I'm in a minority here" (Oblig, KiCad forum, 2026-04-30)
- What users want: a release with fixes and no new features (forum 68747, post 48 asks for a one-year feature freeze); old projects that open and work, as one user says of Altium (forum 67751, post 84).

### 10. Getting a new part into KiCad takes too long

- Pain: When a part is not in the stock library, users must find or draw the symbol, footprint and 3D model and enter each one separately.
- Workflow part: libraries.
- Sources: 6. Forum 53300 (2024), forum 70770 (2026), forum 68747 post 66 (2026), forum 45076 (2023), HN 37694414 (2023), HN 37800572 (2023).
- URLs: https://forum.kicad.info/t/53300 and https://forum.kicad.info/t/70770
- Quote: "By far the most frustrating thing for me using the program is the process of importing new parts into the Parts Library." (CynthiaWebster, KiCad forum, 2024-08-25)
- What users want: paste a part number and get the part, as in Altium with Octopart (forum 70770, posts 1 and 24), or EasyEDA with LCSC (HN 37694414). Users now rely on plugins such as easyeda2kicad, Ki-nTree and the JLC library loader.

### 11. KiCad became slower and heavier

- Pain: Schematic, board and 3D loading got slower in KiCad 8; KiCad 9 and 10 feel memory-heavy; some tools such as smooth zoom and length tuning are slow.
- Workflow part: general (performance).
- Sources: 6. Forum 49007 (2024), forum 67751 post 44 (2026), forum 58780 post 75 (2025), GitLab #25904 (2026), GitLab #23912 (2026), GitLab #26010 (2026).
- URLs: https://forum.kicad.info/t/49007 and https://gitlab.com/kicad/code/kicad/-/issues/25904
- Quote: "loading schematics, PCB layouts and the 3d view of the PCB layout all seem to be much slower than in the past" (cb88, KiCad forum, 2024-03-05)
- What users want: the speed of older versions. One user: "One of the good things is that the application has not been boated and slow so far." (Mats, forum 67751, post 44).

### 12. Schematic and board are two programs joined by a manual update step

- Pain: The schematic and PCB editors exchange data only through "Update PCB" and "Update Schematic", with coarse options, a confusing standalone mode and fragile automatic net names.
- Workflow part: schematic-to-board update.
- Sources: 6. GitLab #7272 (13 up-votes), GitLab #22572, forum 70070 (2026), forum 71155 (2026), forum 68747 post 48 (2026), HN 37800572 (2023).
- URLs: https://gitlab.com/kicad/code/kicad/-/issues/7272 and https://forum.kicad.info/t/70070
- Quote: "its two main features, EESchema and PCBnew, are basically two independent open source projects." (numpad0, Hacker News, 2023-10-07)
- What users want: a dry-run preview where each update action can be turned off (GitLab #7272); "seemless bidirectional commuicarion between schematic and PCB editors" (Docara, forum 68747, post 48).

### 13. Stackup, impedance and net-class setup is manual

- Pain: KiCad does not compute impedance-controlled widths from the stackup, odd layer counts and rigid-flex need tricks, and net-class assignment rules are confusing.
- Workflow part: routing, DRC, settings.
- Sources: 6. HN 37800572 (2023), forum 57136 posts 6 and 20 (2024), GitLab #11158 (25 up-votes), GitLab #3823 (26 up-votes), GitLab #14321 (10 up-votes), GitLab #14446.
- URLs: https://news.ycombinator.com/item?id=37805825 and https://forum.kicad.info/t/57136/20
- Quote: "KiCad desperately needs a stackup-aware constraints system, differential impedance/trace width computation, multi-trace routing" (15155, Hacker News, 2023-10-07)
- What users want: Altium-style impedance profiles that change width and via type on a layer change (forum 57136, post 20).

### 14. Fabrication output is spread over many dialogs and presets

- Pain: Plot and export options are scattered, and the KiCad 9 jobsets bring their own gaps such as fixed PDF file names; a removed checkbox can block an output that worked before.
- Workflow part: fabrication output.
- Sources: 6. GitLab #2475 (37 up-votes, old: 2019, closed by jobsets), GitLab #20474 (26 up-votes), GitLab #20903 (13 up-votes), GitLab #20193, forum 67751 post 15 (2026), forum 68747 post 62 (2026).
- URLs: https://gitlab.com/kicad/code/kicad/-/issues/20474 and https://forum.kicad.info/t/68747/62
- Quote: "Give me the user who suggested to delete checkboxes for Value and Ref in plotting dialog box" (Piotr, KiCad forum, 2026-05-05)
- What users want: one output manager with free file names and per-project presets. Users praise ODB++ export in KiCad 9 (HN 43114622).

### 15. Learning curve and missing documentation

- Pain: New users need much time to learn KiCad, and new features ship before their documentation.
- Workflow part: general.
- Sources: 6. Hackaday LibrePCB review comments (2023), HN 34769574 (2023), forum 46589 (2023), forum 67442 (2026), forum 70717 (2026), forum 68747 post 48 (2026).
- URLs: https://hackaday.com/2023/10/03/review-librepcb-hits-version-1-0/ and https://news.ycombinator.com/item?id=34778876
- Quote: "it is a HUGE time investment for someone to learn to use KiCad from the ground up." (Hackaday commenter, 2023-10)
- What users want: "a proper inbuilt integrated help system per function" (Docara, forum 68747, post 48).

### 16. 3D model paths break and missing models are silent

- Pain: Footprints link to 3D models that do not exist, and the file browser replaces a path variable with an absolute path, which breaks the model for other users.
- Workflow part: 3D, libraries.
- Sources: 6. HN 34769574 (two posts by one user, 2023), forum 54092 (2024), forum 68747 posts 66 and 69 (2026), GitLab #16798 (12 up-votes), GitLab #3792 (7 up-votes), forum thread on V10.04 3D path configuration (2026; summary only).
- URLs: https://news.ycombinator.com/item?id=34808537 and https://gitlab.com/kicad/code/kicad/-/issues/16798
- Quote: "any time you click to change a file, any environment variables you had in the path get replaced with the absolute path" (myself248, Hacker News, 2023-02-13)
- What users want: a clear marker for missing models (GitLab #16798, closed); project-local 3D search paths (GitLab #3792, open).

### 17. Footprint moves and drags break or fail on tracks

- Pain: In the PCB editor, move and rotate break track connections, and drag "gives up" at the first clearance conflict instead of shoving tracks.
- Workflow part: placement.
- Sources: 5. EEVblog "Why is KiCad PCB layout still clunky" (2024), forum 43244 (2023), GitLab #4214 (20 up-votes), GitLab #11312 (28 up-votes, closed), GitLab #15766 (19 up-votes).
- URLs: https://www.eevblog.com/forum/kicad/why-is-kicad-pcb-layout-still-clunky/ and https://gitlab.com/kicad/code/kicad/-/issues/4214
- Quote: "Drag mode gives up far too easily -- highlighting a trace overlap and throwing up its arms in despair." (ebastler, EEVblog, 2024-08-12)
- What users want: push-and-shove while dragging a part, and drag of several parts with their tracks. One user names Target 3001, where traces follow a moved connector (forum 43244).

### 18. Settings, output presets and library tables live outside the project

- Pain: Plot and export settings, library descriptions and settings are stored per computer, so moving a project or upgrading KiCad loses them.
- Workflow part: settings, fabrication output, project start.
- Sources: 5. Forum 67751 posts 15 and 23 (2026), forum 60666 (2025), forum 41870 (2023), GitLab #21263, forum thread "V10.04 Configure Paths Questions and Issue w User 3D" (2026; title and summary only).
- URLs: https://forum.kicad.info/t/67751/23 and https://gitlab.com/kicad/code/kicad/-/issues/21263
- Quote: "I wish it would just read the current version 9 setup and migrate everything over to the version 10." (cheezemanrich, KiCad forum, 2026-03-23)
- What users want: export settings stored in the project (forum 67751, post 15); library tables imported on upgrade (GitLab #21263); library descriptions bound to the library, not hidden in a per-computer configuration file (forum 60666, post 22).

### 19. Reusing a circuit in another project is cumbersome

- Pain: Copying a block of schematic and its routed layout into another project needs several manual steps, and symbol-to-footprint links break on paste.
- Workflow part: schematic-to-board update, project start.
- Sources: 5. Forum 43285 (2023), forum 67751 post 31 (2026), GitLab #2409 (10 up-votes), GitLab #2263 (78 up-votes, closed by design blocks in KiCad 9), GitLab #2508 (69 up-votes, closed by design blocks).
- URLs: https://forum.kicad.info/t/43285 and https://gitlab.com/kicad/code/kicad/-/issues/2409
- Quote: "this issue is one of the most annoying details that drive me crazy" (Kedarius, KiCad forum, 2023-06-26)
- What users want: copy and paste of schematic and layout together that keeps the links, and Altium's "manual reconciliation" of broken symbol-footprint links (quoted in forum 43285, post 3). Users praise the KiCad 9 design blocks (HN 43114622).

### 20. One project at a time

- Pain: Products with several boards need several projects and many windows, with no workspace that holds them together.
- Workflow part: project start.
- Sources: 5. GitLab #2355 (54 up-votes), GitLab #15272 (36 up-votes), forum 70160 (2026), forum 70070 (2026), forum thread "Multiboard support" (2023; title only).
- URLs: https://gitlab.com/kicad/code/kicad/-/issues/15272 and https://forum.kicad.info/t/70160
- Quote: "Working with multiple projects simultaneously is a bit tedious currently, even for non-Mac users." (jusaca, KiCad forum, 2026-07-03)
- What users want: "a tabbed design, similar to browsers, with a project overview on the side" (same post).

### 21. Symbol search does not find basic parts

- Pain: The symbol chooser ranks results poorly, so a new user who types "resistor", "r" or "1.25" does not find the obvious part first.
- Workflow part: symbol placement, libraries.
- Sources: 5. Forum 70194 "The search engine in KiCad is an absolute nightmare" (2026, 40 posts), GitLab #16974 (13 up-votes), GitLab #15391 (13 up-votes), GitLab #17554, GitLab #20541.
- URLs: https://forum.kicad.info/t/70194 and https://gitlab.com/kicad/code/kicad/-/issues/15391
- Quote: "If I don't know the exact name of the element in KiCad then finding it is simply a nightmare." (Jedrek, KiCad forum, 2026-07-04)
- What users want: whole-word matches on top (paulvdh, same thread, post 18), highlighted matches (GitLab #17554), and a tree-style parts picker (GitLab #15391). A forum regular agreed that this "results in frustration with people attempting to use KiCad for the fist time" (post 22).

### 22. Buses and hierarchy are hard to use

- Pain: Bus syntax is text-based and undocumented, bus branching is clumsy, and multi-page schematics require hierarchical sheets.
- Workflow part: wiring.
- Sources: 5. Forum 46589 (2023), GitLab #13673 (18 up-votes), GitLab #15836 (25 up-votes), GitLab #3850 (15 up-votes), forum 68747 post 48 (2026).
- URLs: https://forum.kicad.info/t/46589 and https://gitlab.com/kicad/code/kicad/-/issues/13673
- Quote: "It's also not clear what is meant by giving the bus a name." (Joe_Beazelman, KiCad forum, 2023-11-30)
- What users want: graphical bus splitting like VHDL slicing (GitLab #13673); "multiple printed sheet from one schematic and not have to use Hierachical workflow" (forum 68747, post 48).

### 23. Design review, diff and team work need outside tools

- Pain: There is no read-only viewer mode, no built-in comments, and visual diffs need tools such as KiRI that do not suit every company.
- Workflow part: general, project.
- Sources: 5. GitLab #5340 (32 up-votes), GitLab #22918 (15 up-votes), GitLab #3865 (53 up-votes, closed), forum 68747 post 19 (2026), forum 41870 (2023).
- URLs: https://gitlab.com/kicad/code/kicad/-/issues/5340 and https://forum.kicad.info/t/68747/19
- Quote: "Personally, I would rather have the ability to do diffs than the verification feature you requested." (TeodorSY, KiCad forum, 2026-04-30)
- What users want: a viewer mode where "absolutely nothing can be modified" (GitLab #5340) and comment layers for reviews (forum 68747, post 19).

### 24. Panelization is missing

- Pain: KiCad has no panel editor, and the KiKit plugin needs scripting and fails on complex outlines.
- Workflow part: fabrication output.
- Sources: 4. Forum 57136 posts 62, 66, 80 and 90 (2025), forum 68747 post 27 (2026), GitLab #2180 (14 up-votes, closed), HN 23062174 (old: 2020).
- URLs: https://forum.kicad.info/t/57136/62 and https://forum.kicad.info/t/57136/80
- Quote: "KiCad doesn't support it, and none of the solutions currently offered work really well in all cases." (Richard_Unger, KiCad forum, 2025-01-03)
- What users want: a GUI panel tool. Altium's panel feature is named (forum 57136, post 62); Horizon EDA has panelization (HN 23062174, old). A KiCad developer said the team does not plan it (forum 57136, post 84).

### 25. DRC and ERC results are hard to work through

- Pain: Violations are not grouped by type, several violations cannot be excluded at once, and the context menu on a marker lacks the useful actions.
- Workflow part: DRC.
- Sources: 4. GitLab #16922 (11 up-votes), GitLab #14428 (8 up-votes), GitLab #21770 (7 up-votes), forum 57136 posts 130 and 142 (2025).
- URLs: https://gitlab.com/kicad/code/kicad/-/issues/16922 and https://gitlab.com/kicad/code/kicad/-/issues/21770
- Quote: "The context menu for drc error markers is currently populated with many nonfunctional or at least unrelated commands." (GitLab #16922, 2024-02-09)
- What users want: the DRC dialog's context actions on the canvas marker, and violations grouped by rule. Users praised Altium's rule editor GUI (forum 57136, post 142); KiCad 10 added a graphical rule editor.

### 26. Visual defaults change with no setting to restore them

- Pain: KiCad 9 changed through-hole pad colours, KiCad 10 added red warning lines on move and a lasso default, and the old look is either impossible or only in a hidden advanced-config file.
- Workflow part: settings, general UI.
- Sources: 4. Forum 58780 (2025, 72 posts), forum 68857 (2026), forum 68398 (2026, 42 posts), forum 70664 "Pin 1 should not be marked with an arrow" (2026; title only).
- URLs: https://forum.kicad.info/t/58780 and https://forum.kicad.info/t/68398
- Quote: "Why having this so difficult to set as in an obscure file setting, and not in a config menu?" (maui, KiCad forum, 2025-02-23)
- What users want: a setting in the Preferences dialog for each visible change. A KiCad developer asked for evidence that new users need it (forum 58780, post 72).

### 27. Net labels and net names confuse users

- Pain: The label dialog asks for a name on a net that a power symbol already names, and automatic net names contain reference designators that change on re-annotation.
- Workflow part: wiring, annotation.
- Sources: 4. Forum 68747 post 16 (2026), forum 71155 (2026), GitLab #5151 (16 up-votes), GitLab #11426 (26 up-votes).
- URLs: https://forum.kicad.info/t/68747/16 and https://forum.kicad.info/t/71155
- Quote: "Therefore the label dialog confuses the heck out of me." (DanielKa, KiCad forum, 2026-04-30)
- What users want: "One net, one name" (same post); stable automatic net names (forum 71155, post 3); rename of a net in one action (GitLab #5151). The same post says: "Placing labels on a wire/net was so easy in EAGLE."

### 28. Zone priority in KiCad 10 takes more steps

- Pain: KiCad 10 moved zone priority into the Zone Manager list and changed fill results, so an edit that took one dialog now takes several.
- Workflow part: zones.
- Sources: 3. Forum 67442 (2026, 92 posts), GitLab #23611 (21 up-votes), forum 71353 (2026).
- URLs: https://forum.kicad.info/t/67442 and https://gitlab.com/kicad/code/kicad/-/issues/23611
- Quote: "For me this change presents a significantly longer workflow." (Janik, KiCad forum, 2026-03-26)
- What users want: priority set from the zone's own dialog as in KiCad 9; two-way highlight between the Zone Manager and the board (forum 67442, post 31); layer selection for many zones at once (post 27).

### 29. Local symbol changes are invisible

- Pain: Users cannot see whether a placed symbol differs from its library, and "Compare Symbol with Library" reports false differences.
- Workflow part: libraries, symbol placement.
- Sources: 3. Forum 68747 posts 5, 14 and 36 (2026), forum 55598 (2024), forum 39271 (2022-12 to 2023-01).
- URLs: https://forum.kicad.info/t/68747/5 and https://forum.kicad.info/t/68747/36
- Quote: "I placed a symbol directly from the library, made no changes and was told both the Reference and the Value were different" (dennischi, KiCad forum, 2026-05-01)
- What users want: a visible marker on changed symbols and a multi-symbol compare (forum 68747, post 14).

### 30. Dialog keyboard handling and units are inconsistent

- Pain: Tab order in property dialogs is inconsistent, arrow keys do not work in tables, and the unit (mm, mil, inch) changes only in the main window.
- Workflow part: general UI (dialogs).
- Sources: 3. Forum 58170 posts 1 and 36 (2025), GitLab #16957 (6 up-votes), forum 59710 (2025).
- URLs: https://forum.kicad.info/t/58170 and https://gitlab.com/kicad/code/kicad/-/issues/16957
- Quote: "mils, mm, inches are only changable in the main window" (myne, KiCad forum, 2025-02-26)
- What users want: unit entry in every dialog, a predictable tab order, and spreadsheet-like editing of many objects (forum 58170, post 40).

### Pains with less evidence

These came up in one or two sources only. They are not ranked.

- Annotation styles: GitLab #2403 (26 up-votes) asks for more reference-designator formats; GitLab #19828 says paste annotates even with auto-annotate off.
- Undo: GitLab #19566 asks that undo move the view to the changed item; GitLab #19549 asks for an undo history list. Each has under 5 up-votes.
- Selection: the KiCad 10 lasso toggle (forum 68398) and a polygon selection mode (GitLab #1977, closed).
- No Z-order for graphic items (forum 68747, post 124; GitLab #11934, 40 up-votes).
- Simple 3D body generation inside the footprint editor, which Altium has (forum 57136, posts 8 and 31).
- Copying tracks to several layers (forum 68747, post 122).
- Via stitching and via fencing are not built in. Several users ask for them in 2026 (forum 68747, posts 26, 58 and 71: "At this point I just want built-in via stitching."). GitLab #2082 (106 up-votes) is closed; I did not check what closed it.
- Linux packaging and Wayland (forum 67751, posts 5 and 122; HN 44297381). I did not read the Wayland thread.

## Part 2: what users praise in KiCad and would not want to lose

- The push-and-shove router. "when it comes to single-track routing, Kicad currently boasts the world's best drawing engine." (Muzaffer_Nizam, forum 68747, post 96, 2026). Shove mode made one Protel user switch (forum 57136, post 2). https://forum.kicad.info/t/68747/96
- Simple menus compared with Altium. "KiCad has simple and understandable menus, unlike Altium which has nested and confusing menus." (safecv, forum 57136, post 18, 2024). Another user: "kicad's user interface is light years ahead of Altium's" (DiBosco, post 32). https://forum.kicad.info/t/57136/18
- The stock library. "They also have a better built-in library than I've ever encountered in a paid tool" (stn8188, HN, 2023). https://news.ycombinator.com/item?id=37802326
- The DRC rule engine. One user who ported Altium and OrCAD designs found it "**really** powerful" (Heath_Raftery, forum 57136, post 45). Another: "KiCad DRC is now wonderful" (post 130). https://forum.kicad.info/t/57136/45
- Scripting, the CLI and CI. "One thing that KiCAD can and Altium can't is scripting." (trancecat, forum 57136, post 10). The KiCad 7 CLI for BOM, netlist and Gerber export was called "incredible" (HN 34769897). https://forum.kicad.info/t/57136/10
- Open files and no licence lock-in. A former Altium user values "the certainty that my projects are not trapped in an expensive licensing model of a closed ecosystem" (wiser, forum 70030, 2026). https://forum.kicad.info/t/70030
- Database libraries. "Database support is great." (Nasa, forum 57136, post 66). https://forum.kicad.info/t/57136/66
- Recent workflow features: drag in the schematic and Pack and Move in KiCad 7 (HN 34771323), editable power symbols in KiCad 8 (HN 39488594), design blocks, multi-channel layout and ODB++ in KiCad 9 (HN 43123315 and 43123682).
- Fast bug fixes. One user's bug report "was fixed in less than 24 hours" (JohnSG, forum 68747, post 103).
- Hover-then-key editing. One long-time user prefers pointing at an object and pressing "m" or "r" over click-then-key (rob, forum 70030, post 19). Any change to selection must keep this mode.

## Part 3: interaction ideas users praise in other EDA tools

- Horizon EDA: a "pool" library where a part carries its MPN and maps to symbols and packages. "Highly recommend Horizon for its library management" (twarge, HN 34772033, 2023). Horizon's author built the tool because KiCad lacked orderable parts and a net-aware schematic (https://horizon-eda.readthedocs.io/en/latest/why-another-eda-package.html). In 2026 one user names Horizon and LibrePCB as better for schematic dragging (HN 47459730).
- LibrePCB: an easy first experience and a library manager with Git support. The Hackaday 1.0 review says "the user interface was particularly intuitive for me as a former Eagle user" and notes "the library manager has version control support" (https://hackaday.com/2023/10/03/review-librepcb-hits-version-1-0/).
- EasyEDA: parts from LCSC with assembly data, no BOM or placement-file work. "not having to fiddle with BOM/CPL would be a +1 to EasyEDA" (rgoulter, HN 37698502, 2023). A 2026 user "initially found EasyEDA to be easier to use especially with auto routing" (HN 48795102).
- Altium: part search by part number through Octopart (forum 70770, posts 1 and 24); a graphical design-rule editor that "simply is gold" (jusaca, forum 57136, post 142); impedance profiles that change trace width and via type on a layer change (trancecat, post 20); manual reconciliation of broken symbol-footprint links (quoted in forum 43285, post 3); a simple 3D body tool in the footprint editor (supton, quoted in post 8). URL: https://forum.kicad.info/t/57136/142
- Eagle (now part of Fusion): easy labels on wires (forum 68747, post 16); formatted multi-line descriptions with hyperlinks on symbols, footprints and libraries (forum 60666, post 1); wires that stay attached to a pin until the user removes them (described by a KiCad developer in forum 55598, post 25). URL: https://forum.kicad.info/t/60666
- Target 3001: traces follow a connector when it moves (forum 43244, post 7, 2023). https://forum.kicad.info/t/43244/7
- DipTrace: "the whole thing is basically achieved by left and right clicking, selecting from context menus", with online library integration (iancmceachern, HN 37805716, 2023).
- Onshape, as a model for a toolbar: a search tool at the end of the toolbar, with more tools shown as the window grows (forum 70911, post 1, 2026).
- GIMP and Photoshop, as a model for flyout toolbars: a shorter long press and larger tooltips (eelik, forum 70911, post 11, 2026).
- Flux: I found little independent evidence. The sources are Flux's own pages and press releases (browser-based, real-time collaboration, AI design review). One HN user had only heard "good things" (HN 37804511, 2023).
- tscircuit and circuits-as-code tools: little evidence. The claims (diffable, reviewable designs) come from the project's own pages. One HN user sees "significant benefits to circuits as code" but was not impressed with tscircuit (HN 43799806, 2025). Users praise script-generated footprints (HN 43799431, 2025).

## Sources

Forum threads are at `https://forum.kicad.info/t/<id>`; a post is at `https://forum.kicad.info/t/<id>/<post>`. GitLab issues are at `https://gitlab.com/kicad/code/kicad/-/issues/<id>`. Hacker News items are at `https://news.ycombinator.com/item?id=<id>`.

- KiCad forum threads read: 39271, 41870, 42372, 43244, 43280, 43285, 44870, 45076, 45303, 46589, 47806, 49007, 50572, 53170, 53300, 54092, 54699, 55204, 55598, 56172, 57136, 58170, 58364, 58780, 59710, 60666, 67442, 67751, 67779, 68398, 68747, 68857, 70030, 70070, 70160, 70194, 70717, 70770, 70911, 71155, 71353.
- Hacker News threads read: 23062174 (2020, old), 34769574, 37694414, 37800572, 39488117, 43114622, 43798832, 47453976, 48793542.
- EEVblog: https://www.eevblog.com/forum/kicad/why-is-kicad-pcb-layout-still-clunky/ (2024).
- Hackaday: https://hackaday.com/2023/10/03/review-librepcb-hits-version-1-0/ (2023).
- Horizon EDA: https://horizon-eda.readthedocs.io/en/latest/why-another-eda-package.html
- GitLab issues by up-votes: https://gitlab.com/kicad/code/kicad/-/issues/?sort=popularity
