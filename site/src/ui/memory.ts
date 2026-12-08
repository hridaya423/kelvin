import copy from '../content/copy.json';
import { svg, el } from './dom';
import { section, T, X0 } from './stage';

const BX = 1040;
const BY = 200;
const BIG = 440;

const ARROW =
  '<svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2.5 8h11M9.5 4l4 4-4 4"/></svg>';

function figure<K extends 'p' | 'span'>(tag: K, cls: string, mb: number): HTMLElementTagNameMap[K] {
  const node = el(tag, `fig ${cls}`.trim(), String(mb));
  node.append(el('span', 'fig-unit', 'MB'));
  return node;
}

export function buildMemory(): HTMLElement {
  const { sec, stage, place } = section('memory', 'memory', 840);
  const c = copy.memory;

  const heading = place(el('h2', 'h2 m0', c.h2), { x: X0, y: 96, w: 820, fs: T.title });
  const sub = place(el('p', 'sub m0', c.sub), { x: X0, y: 184, w: 520, fs: T.lead });

  const small = BIG * Math.sqrt(c.pair.kelvin_mb / c.pair.kicad_mb);
  const sx = BX - 60 - small;
  const sy = BY + BIG - small;
  const pair = el('div', 'mem-pair');
  const big = place(el('p', 'pair-line pair-big'), { x: BX, y: BY - 54, w: BIG, fs: T.small });
  big.append(el('span', 'pair-kicad', 'KiCad\u00a010'), figure('span', '', c.pair.kicad_mb));
  const name = place(el('p', 'pair-line pair-name', 'Kelvin'), { x: sx, y: sy - 86, fs: T.small });
  const mb = place(figure('p', 'pair-mb', c.pair.kelvin_mb), { x: sx, y: sy - 52, fs: T.figure });
  const job = place(el('p', 'pair-job', c.pair.job), { x: BX, y: BY + BIG + 14, fs: T.small });
  pair.append(big, name, mb, job);

  const side = place(el('div', 'mem-side'), { x: X0, y: 316, w: 520, fs: T.body });
  const table = el('ul', 'mem-table');
  const most = Math.max(...c.rows.map((r) => r.kicad_mb));
  for (const r of c.rows) {
    const li = el('li');
    const bars = el('span', 'mem-bars');
    for (const [cls, mb] of [['is-kicad', r.kicad_mb], ['is-kelvin', r.kelvin_mb]] as const) {
      const bar = el('i', cls);
      bar.style.setProperty('--p', String(mb / most));
      bars.append(bar);
    }
    li.append(
      el('span', 'mem-job', r.job),
      el('span', 'mem-old', `${r.kicad_mb}\u00a0MB`),
      svg(ARROW),
      el('span', 'mem-new', `${r.kelvin_mb}\u00a0MB`),
      bars,
    );
    table.append(li);
  }
  side.append(table);

  stage.append(heading, sub, pair, side);
  return sec;
}
