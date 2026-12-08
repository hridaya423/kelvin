/**
 * The Kelvin script API: `execute` in the MCP server and every JavaScript plugin.
 *
 * A script is the body of a function. `return` a value to see it (a lone expression or
 * arrow function also works). All calls are synchronous and return plain data, not promises:
 * await is accepted and not needed, and there is no .then or .catch. There are no imports, files, network
 * or timers. All lengths are integers in nanometres: write mm(1.5), read toMm(x).
 * The y axis points down. Every run is one undo step; a script that throws changes nothing.
 * The facade calls (summary, find, near, drc.local) take names and millimetres, as the MCP tools do,
 * or a string with its unit ("87.63mm"); turn a read into millimetres with toMm(x).
 * apply and query take names and ids; a length there is a whole number of nanometres, mm(1.27),
 * or a string with its unit ("1.27mm"), on a sheet too, where it is a multiple of 100 nm. A
 * fraction is refused.
 * Limits of one run: 5 s of script time, 120 s in all, 256 MB of
 * script memory for the run and its nested plugins, 100,000 kelvin calls, 20,000 applied commands,
 * 32 KB of logs. A result comes back cut, with its size, when it is over 3 KB in the reply of the
 * execute tool or of a plugin run in the MCP server, or over 24 KB elsewhere.
 */

declare const params: Record<string, any>;

declare function mm(millimetres: number): number;
declare function mil(mils: number): number;
declare function toMm(nanometres: number): number;
declare function toMil(nanometres: number): number;

/** One footprint of the board. */
interface Footprint {
  id: string;
  reference: string;
  value: string;
  footprint: string;
  layer: "F.Cu" | "B.Cu";
  x: number;
  y: number;
  path: string;
}

/** One symbol instance of the schematic. */
interface SchSymbol {
  id: string;
  document: string;
  sheet: string;
  page: string;
  reference: string;
  value: string;
  lib_id: string;
  x: number;
  y: number;
  path: string;
}

/** One item of a document. For tracks, vias and zones the label is the net name. */
interface Item {
  id: string;
  kind: string;
  document: string;
  x?: number;
  y?: number;
  label?: string;
}

interface Net { code: number; name: string; class: string; pads: number }

/** A command of the engine: kelvin.help(command) gives its arguments. */
interface Call { command: string; args?: object }

interface ItemChange { document: string; id: string; kind: string }
interface Diff { added: ItemChange[]; removed: ItemChange[]; modified: ItemChange[] }
interface Applied { revision: number; description: string; diff: Diff; output?: any[] }

interface Violation { rule: string; severity: "error" | "warning"; text: string; items: { id: string; text: string }[] }
interface Report { errors: number; warnings: number; exclusions: number; rules: { rule: string; severity: "error" | "warning"; count: number }[]; violations: Violation[]; unconnected: Violation[]; parity: Violation[] }

interface Polygon { outline: [number, number][]; holes: [number, number][][] }

/** Thrown by every kelvin call that fails. */
declare class KelvinError extends Error { error: string; target: string; cause: string; hint: string }

/** A part, pad or net name ("U1", "U1.3", "GND"), or [x, y] in mm. */
type Place = string | [number, number];

/** One row of kelvin.find; the fields depend on the kind, such as ref, value, x, y, side for parts (mm). */
type Row = Record<string, string | number | boolean>;

/**
 * File outputs: fab, ibom, model, render3d and layers. Each writes inside the project folder, needs files.write, and writes nothing
 * in a preview. Paths are relative to the project folder, and a link must not lead out of it. No output replaces a KiCad design or library file. A run that writes files lists them in its reply.
 */
interface KelvinExport {
  /** Gerbers, drill files, zip, BOM, placement file, preflight sheet (with a 3D view) and report for a board house: "jlcpcb", "pcbway" or "oshpark". */
  fab(options: { house: string; smd_only?: boolean; drc?: boolean; refill?: boolean; view3d?: boolean; folder?: string }): { house: string; folder: string; files: string[]; bom_lines: number; placements: number; passed: number; warnings: number; failed: number; problems: { level: "warn" | "fail"; check: string; detail: string }[] };
  /** One offline HTML assembly view with its BOM. */
  ibom(options?: { file?: string; tracks?: boolean }): { file: string; bytes: number; parts: number; bom_lines: number };
  /** A binary glTF (.glb) or a .pcb3d archive of the board. */
  model(options: { format: "glb" | "pcb3d"; file?: string; components?: boolean; picture?: boolean }): { file: string; bytes: number };
  /** A PNG of board layers seen from the top, not mirrored: render copper, silkscreen or mask layers to png. layers are KiCad names such as ["F.Cu","Edge.Cuts"]; width 200 to 6000 px (default 2000); margin in mm around the outline (default 3 %), or box [x1,y1,x2,y2] in mm; file defaults to layers/<board>-<layers>.png. */
  layers(options: { layers: string[] | string; file?: string; width?: number; margin?: number; box?: [number, number, number, number]; picture?: boolean }): { file: string; layers: string[]; size: [number, number] };
  /** A PNG of the board seen from the top or the bottom, straight on (angled: true tilts it), width 200 to 4000 px; file defaults to 3d/<board>-<side>.png. */
  render3d(options?: { side?: "top" | "bottom"; file?: string; width?: number; angled?: boolean; picture?: boolean }): { file: string; side: string; size: [number, number] };
}

/**
 * Parts into the project library libs/kelvin-parts: search, import, datasheet and create. The files are written at once, undo does
 * not remove them, and a preview writes nothing. A preview refuses kelvin.parts.import, which would download.
 */
interface KelvinParts {
  /** LCSC search, exact part numbers first. Needs network. */
  search(query: string, limit?: number): { total: number; exact: boolean; parts: { number: string; mpn: string; manufacturer: string; package: string; stock: number }[]; stale: boolean };
  /** Symbol, footprint and 3D model of one LCSC part. Needs network and files.write. */
  import(options: { number: string; replace?: boolean }): any;
  /**
   * The pin table and land pattern of a datasheet PDF as a part spec: SOIC and SOT-23 packages, from TI
   * board layouts, Microchip land pattern tables and suggested pad layout tables. Needs files.read. Check
   * spec.pins before create.
   */
  datasheet(options: { file: string; package?: string; mpn?: string }): { spec: any; package: string; pin_table_page: number; land_pattern_page: number; body_page: number | null; notes: string[] };
  /** Draws a part spec (`kelvin lib create-part --help` lists the fields). Needs files.write. */
  create(options: { spec: any; replace?: boolean }): { symbol_id: string; footprint_id: string; verification: any; notes: string[] };
}

/** A panel of boards in grid order. Sizes and places are in internal units (nm). */
interface KelvinPanelOptions {
  /** Defaults: 1 row of 2 columns, "tabs", rails "top-bottom". */
  rows?: number; columns?: number; separation?: "tabs" | "v-score"; rails?: "none" | "top-bottom" | "left-right" | "frame";
  rail?: number; gap?: number; tabs?: number; tabWidth?: number; biteDrill?: number; bitePitch?: number;
  fiducials?: boolean; tooling?: number; quarters?: number; alternate?: boolean; house?: string;
  also?: string; alsoCopies?: number; output?: string; drc?: boolean;
}

declare namespace kelvin {

  /** The design in brief: board size (mm), copper layers, counts of parts, nets, tracks, vias, unrouted connections, DRC and ERC state, sheets. With of, one part, pad, net or symbol in detail. */
  function summary(of?: string): object;

  /** One item by id, #handle or name ("R1"), or one row per entry of a list. */
  function item(id: string | string[]): any;

  /**
   * Parts, symbols, pads, nets, tracks, vias or zones that match every filter, nearest first with near.
   * The result is an array of rows that also carries matches, showing and the plural of the kind.
   * kelvin.find("track", {net: "GND"}) and kelvin.find("R1") work too.
   * Globs in ref, value and net (R*, U1?, /USB*). Returns every match unless limit is given.
   * kelvin.find({kind: "pad", net: "GND", fields: ["pad", "x", "y", "layers"]})
   */
  function find(query?: { kind?: "part" | "symbol" | "pad" | "net" | "track" | "via" | "zone"; ref?: string; value?: string; net?: string; layer?: string; near?: Place; radius?: number; box?: [number, number, number, number]; fields?: string[]; limit?: number }): Row[] & { matches: number; showing?: string; parts?: Row[]; symbols?: Row[]; pads?: Row[]; nets?: Row[]; tracks?: Row[]; vias?: Row[]; zones?: Row[] };

  /** Everything within radius mm (default 5) of a place, grouped by kind, nearest first. */
  function near(place: Place, options?: { radius?: number; limit?: number }): { near: string; radius_mm: number; [kind: string]: any };

  /** Documents with item counts per kind. */
  function documents(): { document: string; kind: string; items: number; counts: Record<string, number> }[];

  /** Items of the board (the default), of "schematic" (all sheets) or of one named document. box is [x1, y1, x2, y2]. */
  function items(filter?: { document?: string; kind?: string; box?: [number, number, number, number] }): Item[];

  /** Footprints of the board. refs is "R1", "R1,R2", "C*" or a list; an exact reference that does not exist throws. */
  function footprints(refs?: string | string[]): Footprint[];

  function footprint(reference: string): Footprint;

  function symbols(refs?: string | string[]): SchSymbol[];

  function nets(): Net[];

  /** The pads of footprints, with their position, net and copper layers. tracks counts the track ends and vias on the pad. */
  function pads(refs?: string | string[]): { id: string; reference: string; number: string; net: string; x: number; y: number; layers: string[]; tracks: number }[];

  function layers(): { active: number; copper_layers: number; layers: { id: number; name: string; user_name: string; copper: boolean; visible: boolean }[] };

  /** The properties of one item by name, as the properties panel names them, such as "Position X", "Orientation", "Net", "Diameter". */
  function properties(id: string): Record<string, any>;

  /** Runs the whole DRC of the board; slow on a large board. kelvin.drc.local checks a region, much faster. */
  const drc: {
    (options?: object): Report;
    /** DRC of one area: box [x1, y1, x2, y2] in mm, the area around near, or the items of parts. Groups violations by rule, positions in mm. */
    local(area: { box?: [number, number, number, number]; near?: Place; radius?: number; parts?: string[]; per_rule?: number }): { check: string; scope: string; revision: number; errors: number; warnings: number; not_checked?: string; took_ms: number; rules: { rule: string; severity: string; count: number; capped?: true; hint: string; violations: { n: number; x: number; y: number; items: string; detail: string }[] }[] };
  };

  /** Runs the whole ERC of the schematic. */
  function erc(options?: object): Report;

  /**
   * Runs engine commands in order as part of this run. Later reads see the changes.
   * If one call of the list fails, none of the list applies and a KelvinError is thrown.
   * With preview the diff is returned and nothing changes.
   * apply("item.move", {ids: [id], dx: mm(1)}) is short for one call.
   * Arguments are read as in the edit tool: ids or names (U1, U1.3, id:<uuid>), lengths as whole nanometres or with a unit ("10mil").
   * board.route takes pad names for from and to: {from: "C50.1", to: "U2.14"}.
   * board.place_footprint takes near: "U2.14" (or "U2", or [x, y] in nm) instead of at, and puts the part
   * at the closest spot that is free of courtyards, tracks and vias; the result has placed_mm.
   */
  function apply(calls: Call | Call[], options?: { preview?: boolean }): Applied;
  function apply(command: string, args: object, options?: { preview?: boolean }): Applied;

  /** Runs body; takes its changes back if it throws a KelvinError or returns false. For try-and-keep-if-valid loops. */
  function attempt<T>(body: () => T): { ok: true; value: T } | { ok: false; value?: T; error?: KelvinError };

  /** Runs one engine query by name, such as query("item", {id}) for the KiCad text of an item. */
  function query(name: string, args?: object): any;

  /** Without words, the counts and the largest groups of the engine commands and queries. */
  function commands(): { commands: number; queries: number; groups: string; hint: string };
  /** Names and titles of the engine commands and queries whose name or text holds all words. */
  function commands(filter: string): { name: string; kind: "command" | "query"; title: string }[];

  /** The description and the argument schema of one command or query. */
  function help(name: string): { name: string; kind: string; title: string; description: string; args: object };

  /** The references of the parts the user has selected in the app. Empty outside the app. */
  function selection(): string[];

  /** The plugins that mount mcp, with their parameters. */
  function plugins(): { id: string; name: string; description: string; params: object[] }[];

  /** Runs a JavaScript plugin as part of this run and returns its result. */
  function plugin(id: string, params?: Record<string, any>): any;

  namespace board {

    /** The board outline from Edge.Cuts: polygons with their holes (cutouts). closed is false when the edges do not close. */
    function outline(): { closed: boolean; polygons: Polygon[] };

    /** For each point, the filled copper zones that cover it, one entry per net and layer. */
    function zonesAt(points: [number, number][]): { net: string; layer: string }[][];

    /** The copper zones of a net, one per distinct outline. */
    function pours(net: string): { id: string; name: string; layers: string[] }[];

    /**
     * Where board.stitch_vias would try a via, without running DRC: places are [x, y, fits] in nm.
     * Along the board edge for net, or along the outline of the zone id.
     */
    function stitchPlan(options: { net?: string; zone?: string; spacing?: number; offset?: number; diameter?: number; drill?: number }): { places: [number, number, boolean][]; diameter: number; drill: number; offset: number; clearance: number };
  }

  const blender: {
    /**
     * Writes a studio lighting and camera script beside a model and, when Blender is installed, renders it in
     * the background (render) or opens Blender with it (open). Needs files.write and programs.open.
     */
    open(options: { model: string; look?: "porcelain" | "dark" | "warm"; open?: boolean; render?: boolean; samples?: number; resolution?: [number, number]; elevation?: number; azimuth?: number }): { script: string; blender: string | null; picture?: string; rendered?: string; opened?: boolean; note?: string };
  };

  const parts: KelvinParts;

  /** Panels: plan returns the geometry and the mechanical problems; write saves <board>-panel.kicad_pcb with its project, runs DRC and compares it with the boards it holds. */
  const panel: {
    plan(options?: KelvinPanelOptions): { panel: [number, number, number, number]; size: [number, number]; boards: { source: number; rings: [number, number][][]; box: [number, number, number, number] }[]; rails: [number, number, number, number][]; tabs: { box: [number, number, number, number]; bites: [number, number][] }[]; material: [number, number][][]; scores: [number, number][][]; fiducials: [number, number][]; tooling: [number, number][]; biteDrill: number; toolingDrill: number; problems: { level: "error" | "warn"; text: string; at?: [number, number] }[] };
    write(options: KelvinPanelOptions): { board: string; files: string[]; size: [number, number]; notes: string[]; dropped: string[]; drc?: { panel: number; inherited: number; new: number; added: { title: string; count: number; example: string }[]; lost: number; missing: { title: string; count: number; example: string }[] }; problems: { level: "error" | "warn"; text: string; at?: [number, number] }[] };
  };

  function log(...values: any[]): void;
}

declare namespace kelvin {
  const _export: KelvinExport;
  export { _export as export };
}
