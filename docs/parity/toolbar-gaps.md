# Toolbar gaps

KiCad toolbar actions that Kelvin does not offer in the strip or the flyout. Copied from the `NOT_IN_KELVIN` constants of the hand-typed toolbar tests (`shell/board_toolbar_tests.rs`, `shell/sheet_toolbar_tests.rs`, `shell/footprint_toolbar_tests.rs`) before those tests were deleted. The board list was recovered from git history (`9285f14db`), because Papp-04 deleted the board test file before this copy was made.

## Board editor

| KiCad action |
| --- |
| `pcbnew.Control.zoneDisplayOutlines` |
| `pcbnew.Control.zoneDisplayTesselation` |
| `common.Control.toggleBoundingBoxes` |
| `common.Control.new` |
| `common.Control.open` |

## Schematic editor

| KiCad action |
| --- |
| `common.Control.toggleBoundingBoxes` |
| `common.Control.new` |
| `common.Control.open` |

## Footprint editor

| KiCad action |
| --- |
| `common.Control.toggleBoundingBoxes` |
