/**
 * The Kelvin script API: `execute` in the MCP server and every JavaScript plugin.
 *
 * A script is the body of an async function. `return` a value to see it (a lone expression or
 * arrow function also works). All calls are synchronous. There are no imports, files, network
 * or timers. All lengths are integers in nanometres: write mm(1.5), read toMm(x).
 * The y axis points down. Every run is one undo step; a script that throws changes nothing.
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
interface Report { errors: number; warnings: number; exclusions: number; violations: Violation[]; unconnected: Violation[]; parity: Violation[] }

interface Polygon { outline: [number, number][]; holes: [number, number][][] }

/** Thrown by every kelvin call that fails. */
declare class KelvinError extends Error { error: string; target: string; cause: string; hint: string }

declare namespace kelvin {

  /** Project name, revision, documents with item counts per kind, sheets. */
  function summary(): { project: string | null; revision: number; documents: { document: string; kind: "board" | "schematic" | "footprint" | "drawing_sheet"; items: number; counts: Record<string, number> }[]; sheets: object[] };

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

  /** Runs the whole DRC of the board. */
  function drc(options?: object): Report;

  /** Runs the whole ERC of the schematic. */
  function erc(options?: object): Report;

  /**
   * Runs engine commands in order as part of this run. Later reads see the changes.
   * If one call of the list fails, none of the list applies and a KelvinError is thrown.
   * With preview the diff is returned and nothing changes.
   * apply("item.move", {ids: [id], dx: mm(1)}) is short for one call.
   */
  function apply(calls: Call | Call[], options?: { preview?: boolean }): Applied;
  function apply(command: string, args: object, options?: { preview?: boolean }): Applied;

  /** Runs body; takes its changes back if it throws a KelvinError or returns false. For try-and-keep-if-valid loops. */
  function attempt<T>(body: () => T): { ok: true; value: T } | { ok: false; value?: T; error?: KelvinError };

  /** Runs one engine query by name, such as query("item", {id}) for the KiCad text of an item. */
  function query(name: string, args?: object): any;

  /** Names and titles of the engine commands and queries whose name or text holds all words. */
  function commands(filter?: string): { name: string; kind: "command" | "query"; title: string }[];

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
  }

  function log(...values: any[]): void;
}
