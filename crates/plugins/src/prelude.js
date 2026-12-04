"use strict";
(() => {
  const host = globalThis.__kelvinHost;
  const write = globalThis.__kelvinLog;
  delete globalThis.__kelvinHost;
  delete globalThis.__kelvinLog;

  class KelvinError extends Error {
    constructor(failure) {
      const target = failure.target ? ` (${failure.target})` : "";
      super(`${failure.error}${target}: ${failure.cause}`);
      this.name = "KelvinError";
      this.error = failure.error;
      this.target = failure.target || "";
      this.cause = failure.cause;
      this.hint = failure.hint || "";
    }
  }

  const call = (op, args) => {
    const reply = JSON.parse(host(op, JSON.stringify(args ?? {})));
    if (reply.err) throw new KelvinError(reply.err);
    return reply.ok;
  };

  const bad = (target, cause, hint) =>
    new KelvinError({ error: "bad arguments", target, cause, hint });

  const plain = (_, value) => {
    if (typeof value === "bigint") return Number.isSafeInteger(Number(value)) ? Number(value) : String(value);
    if (value instanceof Map) return Object.fromEntries(value);
    if (value instanceof Set) return Array.from(value);
    return value;
  };
  const stringify = (value) => (value === undefined ? "" : (JSON.stringify(value, plain) ?? ""));

  const shown = (value) => {
    if (typeof value === "string") return value;
    if (value instanceof Error) return `${value.name}: ${value.message}`;
    try {
      return stringify(value) || String(value);
    } catch {
      return String(value);
    }
  };
  const logger = (prefix) => (...values) => {
    const line = prefix + values.map(shown).join(" ");
    write(line.length > 2000 ? `${line.slice(0, 2000)}… (${line.length} characters)` : line);
  };
  const log = logger("");
  globalThis.console = Object.freeze({ log, info: log, debug: log, warn: logger("warning: "), error: logger("error: ") });

  const finite = (name, value) => {
    if (typeof value !== "number" || !Number.isFinite(value)) throw bad(name, `expected a number, found ${shown(value)}`, "");
    return value;
  };
  const units = {
    mm: (value) => Math.round(finite("mm", value) * 1e6),
    mil: (value) => Math.round(finite("mil", value) * 25400),
    toMm: (value) => finite("toMm", value) / 1e6,
    toMil: (value) => finite("toMil", value) / 25400,
  };

  const query = (name, args) => call("query", { name, args: args ?? {} });

  const apply = (first, second, third) => {
    let calls = first;
    let options = second;
    if (typeof first === "string") {
      calls = [{ command: first, args: second ?? {} }];
      options = third;
    } else if (first && !Array.isArray(first)) {
      calls = [first];
    }
    if (!Array.isArray(calls)) throw bad("kelvin.apply", "expected a call or a list of calls", 'kelvin.apply([{command: "item.move", args: {...}}])');
    return call("apply", { calls, preview: Boolean(options && options.preview) });
  };

  const attempt = (body) => {
    const mark = call("mark");
    let value;
    try {
      value = body();
      if (value && typeof value.then === "function") throw new TypeError("kelvin.attempt takes a function that is not async");
    } catch (error) {
      call("rewind", { mark });
      if (error instanceof KelvinError) return { ok: false, error };
      throw error;
    }
    if (value === false) {
      call("rewind", { mark });
      return { ok: false, value };
    }
    call("release", { mark });
    return { ok: true, value };
  };

  const documents = () => query("summary").documents;
  const documentNames = (wanted) => {
    const all = documents();
    if (wanted === undefined) {
      const board = all.filter((d) => d.kind === "board");
      return (board.length ? board : all.filter((d) => d.kind === "schematic")).map((d) => d.document);
    }
    const ofKind = all.filter((d) => d.kind === wanted).map((d) => d.document);
    return ofKind.length ? ofKind : [wanted];
  };

  const items = (filter = {}) => {
    const { document, ...rest } = filter;
    const schematicOnly = ["symbol", "wire", "bus", "junction", "no_connect", "label", "global_label", "hierarchical_label", "sheet"];
    const names = documentNames(document ?? (schematicOnly.includes(rest.kind) ? "schematic" : undefined));
    return names.flatMap((name) =>
      query("items", { limit: 2147483647, ...rest, document: name }).items.map((item) => ({ ...item, document: name })),
    );
  };

  const pattern = (text) =>
    new RegExp(`^${text.replace(/[.+^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*").replace(/\?/g, ".")}$`, "i");

  const wantedList = (refs) =>
    (Array.isArray(refs) ? refs : String(refs).split(/[\s,]+/)).filter((text) => text !== "");

  const byReference = (list, refs, kind) => {
    if (refs === undefined || refs === null) return list;
    const found = new Set();
    for (const wanted of wantedList(refs)) {
      const match = pattern(wanted);
      const hits = list.filter((item) => match.test(item.reference));
      if (hits.length === 0 && !/[*?]/.test(wanted)) {
        const prefix = wanted.replace(/\d+$/, "");
        const near = list.filter((item) => item.reference.replace(/\d+$/, "") === prefix).slice(0, 8).map((item) => item.reference);
        throw new KelvinError({
          error: `no ${kind} has this reference`,
          target: wanted,
          cause: `the design has ${list.length} ${kind}s`,
          hint: near.length ? `similar references: ${near.join(", ")}` : `kelvin.${kind}s() lists them`,
        });
      }
      for (const hit of hits) found.add(hit);
    }
    return list.filter((item) => found.has(item));
  };

  const footprints = (refs) => byReference(query("components").footprints, refs, "footprint");
  const symbols = (refs) => byReference(query("components").symbols, refs, "symbol");
  const footprint = (ref) => {
    const hits = footprints(ref);
    if (hits.length !== 1) throw bad("kelvin.footprint", `${shown(ref)} names ${hits.length} footprints`, "use kelvin.footprints for lists");
    return hits[0];
  };

  const properties = (id) => {
    const out = {};
    for (const property of query("item.properties", { id }).properties) {
      const value = property.value;
      out[property.name] = value !== null && typeof value === "object" && "name" in value ? value.name : value;
    }
    return out;
  };

  const violations = (name, options) => {
    const report = query(name, options);
    const flat = (page) =>
      (page?.markers ?? []).map((marker) => ({
        rule: marker.key.split("|")[0],
        severity: marker.severity,
        text: marker.text,
        items: marker.items,
      }));
    const [first, second, third] = report.pages;
    return {
      errors: report.errors,
      warnings: report.warnings,
      exclusions: report.exclusions,
      violations: flat(first),
      unconnected: flat(second),
      parity: flat(third),
    };
  };

  const kelvin = Object.freeze({
    query,
    apply,
    attempt,
    summary: () => query("summary"),
    documents,
    items,
    footprints,
    footprint,
    symbols,
    nets: () => query("nets").nets,
    layers: () => query("layers"),
    properties,
    drc: (options) => violations("drc.markers", options),
    erc: (options) => violations("erc.markers", options),
    board: Object.freeze({ outline: () => call("outline") }),
    selection: () => call("selection"),
    commands: (filter) => call("commands", { filter: filter ?? "" }),
    help: (name) => call("help", { name }),
    log,
    ...units,
  });

  Object.defineProperties(globalThis, {
    kelvin: { value: kelvin, enumerable: true },
    KelvinError: { value: KelvinError },
    __kelvinRun: {
      value: async (body) => {
        const given = globalThis.params;
        let value = await body(kelvin, given);
        if (typeof value === "function") value = await value(kelvin, given);
        return stringify(value);
      },
    },
  });
  for (const [name, value] of Object.entries(units)) Object.defineProperty(globalThis, name, { value });
})();
