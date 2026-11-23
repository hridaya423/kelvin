# Polish list

The relay's ruling of 2026-11-23 19:58 on the user's word ("if its really a text difference then it can lowk just be ignored"): a row whose only difference from KiCad is a wording, a label or message text, a look or a colour, or a missing snapshot verdict is verified, and its difference goes here. The user's polish phase takes this list. One line per row or dialog: `- <lane> | <row name> | <the difference, or "snapshot verdict open">`. Add lines at the end; the file merges by union.

- checks | DRC engine: Interactive courtyard clearance (live during move) | result correct; time open: the query is not cached over the moves, about 0.5 s a move in the debug build on boards of 1,100 to 1,500 footprints
- checks | DRC engine: cache the courtyard conflicts over the moves of the move tool | result equal to a fresh engine on 3 corpus boards (test `the_cached_conflicts_equal_those_of_a_fresh_engine_on_the_boards_of_the_corpus`); time not measured in the release profile
- checks | **Electrical Rules Checker** (`dialog_erc`) | snapshot verdict open; the Show all errors choice has no KiCad oracle
