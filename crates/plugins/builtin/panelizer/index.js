const rails = { "Top/bottom": "top-bottom", "Left/right": "left-right", "All four": "frame", None: "none" };
const report = kelvin.panel.write({
  rows: params.rows,
  columns: params.columns,
  separation: params.separation === "V-score" ? "v-score" : "tabs",
  rails: rails[params.rails],
  rail: mm(params.rail_mm),
  gap: mm(params.gap_mm),
  tabs: params.tabs,
  tabWidth: mm(params.tab_mm),
  quarters: parseInt(params.turn, 10) / 90,
  alternate: params.alternate,
  fiducials: params.fiducials,
  tooling: mm(params.tooling_mm),
  house: params.house,
  also: params.also,
  alsoCopies: params.also_copies,
  drc: params.drc,
  replace: params.replace,
});
const failed = report.problems.filter((problem) => problem.level === "error");
const checks = !report.drc ? "DRC was not run" : report.drc.new === 0 ? "DRC: nothing new over the boards it is made of" : `DRC: ${report.drc.new} new: ${report.drc.added.map((row) => `${row.count} × ${row.title}`).join(", ")}`;
const size = report.size.map((side) => Number(toMm(side).toFixed(2)));
return {
  summary: [`Panel of ${size[0]} x ${size[1]} mm`, checks, ...failed.map((problem) => problem.text), ...report.notes],
  board: report.board,
  files: report.files,
  size_mm: report.size.map((side) => Number(toMm(side).toFixed(3))),
  drc: report.drc,
  problems: report.problems.map(({ level, text }) => `${level}: ${text}`),
  notes: report.notes,
  dropped: report.dropped,
  clean: failed.length === 0 && (!report.drc || report.drc.new === 0),
};
