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

  const query = (name, args) => {
    try {
      return call("query", { name, args: args ?? {} });
    } catch (error) {
      const instead = error instanceof KelvinError ? guessed(name, args ?? {}) : undefined;
      if (instead === undefined) throw error;
      return instead();
    }
  };

  const guessed = (name, args) => {
    const word = String(name).toLowerCase().replace(/[._](get|check|run|find|list|info|report)$/, "").replace(/^(board|pcb|check)[._]/, "");
    const ids = args.ids ?? args.id ?? args.uuid ?? args.handle;
    const ref = args.reference ?? args.ref ?? args.refs ?? args.name;
    if (/^items?$/.test(word) && ids !== undefined) return () => item(ids);
    if (/^(footprint|part|component)s?$/.test(word)) {
      if (ids !== undefined) return () => item(ids);
      if (ref !== undefined) return () => find({ kind: "part", ref, fields: ["*"] });
    }
    if (/^symbols?$/.test(word) && ref !== undefined) return () => find({ kind: "symbol", ref, fields: ["*"] });
    if (/^(tracks?|vias?|pads?|zones?|nets?)$/.test(word) && ids === undefined) return () => find(word, args);
    if (word === "drc" || word === "erc") return () => kelvin[word]();
    return undefined;
  };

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

  const own = (map, key) => typeof key === "string" && Object.prototype.hasOwnProperty.call(map, key);
  const hide = (target, values) => {
    for (const [name, value] of Object.entries(values)) Object.defineProperty(target, name, { value, writable: true, configurable: true });
    return target;
  };

  const kinds = { part: "part", symbol: "symbol", pad: "pad", net: "net", track: "track", via: "via", zone: "zone", footprint: "part", footprints: "part", parts: "part", component: "part", components: "part", symbols: "symbol", pads: "pad", pin: "pad", pins: "pad", nets: "net", tracks: "track", segment: "track", segments: "track", vias: "via", zones: "zone", keepout: "zone", keepouts: "zone" };
  const plural = { part: "parts", symbol: "symbols", pad: "pads", net: "nets", track: "tracks", via: "vias", zone: "zones" };
  const columns = { rotation: "rot", orientation: "rot", reference: "ref", position: "at", pos: "at", width_mm: "width", diameter: "size", number: "pad", pin: "pad", netname: "net" };
  const refAliases = ["reference", "refs", "part", "component", "parts"];
  const padPattern = /^[A-Za-z]+[0-9]+[.:][A-Za-z0-9]+$/;
  const idPattern = /^(id:)?(#[0-9a-fA-F]{4,}|[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12})$/;

  const inNm = (point) => {
    const pair = Array.isArray(point) ? point : [point?.x, point?.y];
    const millimetres = !Array.isArray(point) || pair.some((v) => !Number.isInteger(v)) || pair.every((v) => Math.abs(v) < 2000);
    return millimetres ? pair.map((v) => Math.round(v * 1e6)) : pair;
  };

  const item = (id) => (Array.isArray(id) ? id.map(item) : call("item", { id }));

  const filterOf = (first, second) => {
    const shape = 'kelvin.find({kind: "pad", ref: "U1"}), kelvin.find("track", {net: "GND"})';
    let given = first ?? {};
    if (typeof given === "string") {
      if (own(kinds, given)) {
        const rest = typeof second === "string" ? (given === "net" ? { net: second } : { ref: second }) : (second ?? {});
        given = { ...rest, kind: given };
      } else if (/^[A-Za-z]+[0-9*?]/.test(given)) {
        given = { ...(second ?? {}), ref: given };
      } else {
        throw bad("kelvin.find", `${shown(given)} is neither a kind nor a reference`, shape);
      }
    }
    if (typeof given !== "object" || Array.isArray(given)) throw bad("kelvin.find", `expected an object of filters, got ${shown(given)}`, shape);
    const filter = { ...given };
    const take = (name) => {
      const value = filter[name];
      delete filter[name];
      return value;
    };
    const into = (name, from) => {
      if (filter[from] === undefined) return;
      if (filter[name] !== undefined) throw bad("kelvin.find", `${from} and ${name} both say which ${name}`, `pass ${name} alone`);
      filter[name] = take(from);
    };
    into("kind", "type");
    for (const alias of refAliases) into("ref", alias);
    for (const alias of ["pad", "pin"]) {
      const value = take(alias);
      if (value === undefined) continue;
      const text = String(value);
      const name = text.includes(".") || text.includes(":") || filter.ref === undefined ? text : `${filter.ref}.${text}`;
      if (filter.ref !== undefined && !name.startsWith(`${filter.ref}.`) && !name.startsWith(`${filter.ref}:`)) throw bad("kelvin.find", `ref ${shown(filter.ref)} and ${alias} ${shown(value)} name different parts`, 'kelvin.find({kind: "pad", ref: "U1.14"})');
      filter.ref = name;
      filter.kind = "pad";
    }
    if (filter.name !== undefined) into(filter.kind === "net" || filter.kind === "nets" ? "net" : "ref", "name");
    if (own(kinds, filter.kind)) filter.kind = kinds[filter.kind];
    if (typeof filter.ref === "string" && padPattern.test(filter.ref) && (filter.kind === undefined || filter.kind === "pad")) {
      filter.kind = "pad";
      filter.ref = filter.ref.replace(":", ".");
    }
    const every = take("detail") === true || take("all") === true || filter.fields === true || filter.fields === "all" || filter.fields === "*";
    if (typeof filter.fields === "boolean") delete filter.fields;
    if (every) filter.fields = ["*"];
    if (typeof filter.fields === "string") filter.fields = filter.fields.split(/[ ,]+/).filter(Boolean);
    if (Array.isArray(filter.fields)) {
      const kind = filter.kind ?? "part";
      const names = filter.fields.map((name) => (own(columns, name) ? columns[name] : name));
      filter.fields = names.flatMap((name) => {
        if (kind === "pad" && name === "layer") return ["layers"];
        if (kind === "pad" && name === "size") return ["w", "h"];
        if (kind === "pad" && name === "ref") return ["pad"];
        if (kind === "part" && name === "layer") return ["side"];
        return [name];
      });
      if (kind === "pad" && !filter.fields.includes("pad") && !filter.fields.includes("*")) filter.fields.unshift("pad");
    }
    return filter;
  };

  const row = (kind, value) => {
    if (kind === "pad" && typeof value.pad === "string") {
      const at = value.pad.lastIndexOf(".");
      const number = value.pad.slice(at + 1);
      const extra = { ref: value.pad.slice(0, at), number, pin: number };
      hide(value, { ...extra, reference: extra.ref });
    }
    if ((kind === "part" || kind === "symbol") && value.ref !== undefined) hide(value, { reference: value.ref });
    return value;
  };

  const found = (reply, kind, name) => {
    const rows = reply[name].map((value) => row(kind, value));
    const plain = rows.slice();
    const body = { ...reply, [name]: plain };
    return hide(rows, {
      kind,
      matches: reply.matches,
      showing: reply.showing,
      [name]: plain,
      items: plain,
      rows: plain,
      toJSON: () => ({ ...body, [name]: rows.slice() }),
    });
  };

  const defaults = { part: ["ref", "value", "x", "y", "side"], pad: ["pad", "net", "x", "y"], symbol: ["ref", "value", "sheet", "x", "y"] };

  const findOne = (filter) => {
    const wanted = filter.kind ?? "part";
    const asked = Array.isArray(filter.fields) ? filter.fields : null;
    const quiet = own(defaults, wanted) && !(asked && (asked.includes("id") || asked.includes("*")));
    const sent = quiet ? { ...filter, fields: [...(asked ?? defaults[wanted]), "id"] } : filter;
    let reply;
    try {
      reply = call("find", sent);
    } catch (error) {
      if (!(error instanceof KelvinError) || error.target !== "kelvin.find fields" || !Array.isArray(filter.fields)) throw error;
      log(`kelvin.find: ${error.cause}; every field is given instead`);
      reply = call("find", { ...filter, fields: ["*"] });
    }
    const name = plural[wanted] ?? "parts";
    if (quiet) {
      for (const one of reply[name]) {
        const id = one.id;
        delete one.id;
        hide(one, { id });
      }
    }
    return found(reply, wanted, name);
  };

  const find = (first, second) => {
    if (typeof first === "string" && idPattern.test(first)) return item(first);
    const filter = filterOf(first, second);
    const ids = filter.id ?? filter.ids ?? (typeof filter.ref === "string" && idPattern.test(filter.ref) ? filter.ref : undefined);
    if (ids !== undefined) {
      const list = (Array.isArray(ids) ? ids : [ids]).map(item);
      return hide(list, { matches: list.length, items: list, rows: list });
    }
    for (const name of ["ref", "net", "value"]) {
      const many = Array.isArray(filter[name]) ? filter[name] : name === "ref" && typeof filter[name] === "string" && filter[name].includes(",") ? filter[name].split(",").map((part) => part.trim()).filter(Boolean) : null;
      if (!many) continue;
      const replies = many.map((one) => find({ ...filter, [name]: one }));
      const kind = filter.kind ?? "part";
      const rows = replies.flatMap((reply) => reply.slice());
      return found({ kind, matches: replies.reduce((sum, reply) => sum + reply.matches, 0), [plural[kind]]: rows }, kind, plural[kind]);
    }
    const reply = findOne(filter);
    if (reply.matches === 0 && typeof filter.ref === "string" && filter.net === undefined && ["net", "track", "via"].includes(filter.kind)) {
      const { ref, ...rest } = filter;
      const byName = findOne({ ...rest, net: ref });
      if (byName.matches > 0) return byName;
    }
    if (reply.matches === 0) {
      const asked = ["ref", "net", "value"].filter((name) => typeof filter[name] === "string" && !/[*?]/.test(filter[name])).map((name) => `${name} ${shown(filter[name])}`);
      if (asked.length) log(`kelvin.find: no ${filter.kind ?? "part"} matches ${asked.join(", ")}; check the spelling with kelvin.find({kind: "net"}) or {kind: "part"}`);
    }
    return reply;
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
  const report = (check) => (options) => {
    const reply = call("report", { check, options: options ?? {} });
    const groups = new Map();
    for (const violation of [...reply.violations, ...reply.unconnected, ...reply.parity]) {
      const key = `${violation.severity} ${violation.rule}`;
      let group = groups.get(key);
      if (!group) {
        group = hide({ rule: violation.rule, severity: violation.severity, count: 0 }, { violations: [] });
        groups.set(key, group);
      }
      group.count += 1;
      group.violations.push(violation);
    }
    const { errors, warnings, exclusions, ...lists } = reply;
    return { errors, warnings, exclusions, rules: [...groups.values()], ...lists };
  };
  const drc = Object.freeze(Object.assign(report("drc"), { local: (options) => call("drc_local", options ?? {}) }));

  const kelvin = Object.freeze({
    query,
    apply,
    attempt,
    summary: (of) => call("summary", of === undefined ? {} : { of }),
    find,
    item,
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
      zonesAt: (points) => call("zones_at", { points: (typeof points?.[0] === "number" ? [points] : [...(points ?? [])]).map(inNm) }),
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
      layers: (options) => call("export_layers", typeof options?.layers === "string" ? { ...options, layers: [options.layers] } : (options ?? {})),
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
