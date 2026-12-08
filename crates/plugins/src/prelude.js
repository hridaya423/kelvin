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

  const kinds = { footprint: "part", footprints: "part", parts: "part", symbols: "symbol", pads: "pad", nets: "net", tracks: "track", vias: "via", zones: "zone" };
  const columns = { rotation: "rot", orientation: "rot", reference: "ref" };
  const find = (filter) => {
    const given = filter ?? {};
    if (typeof given !== "object" || Array.isArray(given)) throw bad("kelvin.find", `expected an object of filters, got ${shown(given)}`, 'kelvin.find({ref: "R1"}) or kelvin.find({kind: "symbol"})');
    const own = (map, key) => typeof key === "string" && Object.prototype.hasOwnProperty.call(map, key);
    const kind = own(kinds, given.kind) ? kinds[given.kind] : given.kind;
    const part = kind === undefined || kind === "part";
    const fields = part && Array.isArray(given.fields) ? given.fields.map((name) => (own(columns, name) ? columns[name] : name)) : given.fields;
    return call("find", { ...given, kind, fields });
  };
  const documents = () => query("summary").documents;
  const items = (filter) => call("items", filter ?? {});
  const parts = (kind) => (refs) => call("parts", { kind, refs: refs ?? null });
  const footprints = parts("footprint");
  const symbols = parts("symbol");
  const footprint = (ref) => {
    const hits = footprints(ref);
    if (hits.length !== 1) throw bad("kelvin.footprint", `${shown(ref)} names ${hits.length} footprints`, "use kelvin.footprints for lists");
    return hits[0];
  };
  const properties = (id) => call("properties", { id });
  const pads = (refs) => call("pads", { refs: refs ?? null });
  const report = (check) => (options) => call("report", { check, options: options ?? {} });
  const drc = Object.freeze(Object.assign(report("drc"), { local: (options) => call("drc_local", options ?? {}) }));

  const kelvin = Object.freeze({
    query,
    apply,
    attempt,
    summary: (of) => call("summary", of === undefined ? {} : { of }),
    find,
    near: (place, options) => call("near", { ...(options ?? {}), place }),
    documents,
    items,
    footprints,
    footprint,
    symbols,
    nets: () => query("nets").nets,
    layers: () => query("layers"),
    properties,
    pads,
    drc,
    erc: report("erc"),
    board: Object.freeze({
      outline: () => call("outline"),
      zonesAt: (points) => call("zones_at", { points }),
      stitchPlan: (options) => call("stitch_plan", options ?? {}),
      pours: (net) => call("pours", { net }),
    }),
    panel: Object.freeze({
      plan: (options) => call("panel_plan", options ?? {}),
      write: (options) => call("panel_write", options ?? {}),
    }),
    parts: Object.freeze({
      search: (query, limit) => call("query", { name: "part.search", args: limit === undefined ? { query } : { query, limit } }),
      import: (options) => call("part_import", options ?? {}),
      datasheet: (options) => call("datasheet", options ?? {}),
      create: (options) => call("part_create", options ?? {}),
    }),
    export: Object.freeze({
      fab: (options) => call("export_fab", options ?? {}),
      ibom: (options) => call("export_ibom", options ?? {}),
      model: (options) => call("export_model", options ?? {}),
      render3d: (options) => call("export_render3d", options ?? {}),
    }),
    blender: Object.freeze({ open: (options) => call("blender_open", options ?? {}) }),
    selection: () => call("selection"),
    plugins: () => call("plugins"),
    plugin: (id, params) => call("plugin", { id, params: params ?? null }),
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
