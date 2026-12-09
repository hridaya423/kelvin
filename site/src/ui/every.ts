import copy from '../content/copy.json';
import rows from '../content/every.json';
import layout from '../content/every-layout.json';
import { el, seconds, times } from './dom';
import { T, type Place } from './stage';

const COL_X = 800;
const ROW_W = 680;
const LIST_MAX = 6;
const INTENT_MS = 80;
const LINGER_MS = 100;
const WARM_MS = 300;

const plot = layout.plot;
const ops = layout.ops;
const unfinished = rows.filter((r) => r.ratio === null);

const rounded = (v: number): string => (v < 10 ? v.toFixed(1) : String(Math.round(v)));
const gain = (v: number): string => `${rounded(v)}×`;

export function mountEvery(stage: HTMLElement, place: Place): void {
  const c = copy.every;
  const boards = c.boards as Record<string, string>;
  const names = c.ops as Record<string, string>;
  const half = plot.pitch / 2;

  const caption = place(el('p', 'col-cap', copy.speed.chart_caption), { x: COL_X, y: 204, w: ROW_W, fs: T.body });

  const list = el('div', 'ev-list');
  const tip = el('div', 'tile tip');
  tip.setAttribute('aria-hidden', 'true');
  tip.hidden = true;

  const row = (cls: string, y: number, name: string, value: string, x: number, share: number) => {
    const node = place(el(cls === 'ev-row' ? 'button' : 'div', cls), { x: COL_X, y: y - half, w: ROW_W, fs: T.small });
    const bar = el('span', 'ev-bar');
    bar.style.setProperty('--share', `${share * 100}%`);
    node.style.setProperty('--vx', `${((x + 18 - COL_X) / ROW_W) * 100}%`);
    node.append(el('span', 'ev-name', name), bar, times(el('span', 'ev-val'), value));
    return node;
  };

  list.append(row('ev-base', plot.kicad_y, c.base, '1', plot.zero + plot.per, 1 / plot.max));

  const detail = (i: number): HTMLElement[] => {
    const o = ops[i];
    const runs = o.runs.map((k) => rows[k]);
    const done = runs.filter((r) => r.ratio !== null && r.kicad !== null);
    const out: HTMLElement[] = [];
    if (done.length <= LIST_MAX) {
      const table = el('table', 'tip-runs');
      const head = el('tr');
      head.append(el('th', '', names[o.id] ?? o.id), el('th', '', c.tip.kicad), el('th', 'tip-kelvin', c.tip.kelvin));
      table.append(head);
      for (const r of done) {
        const line = el('tr');
        line.append(
          el('td', '', boards[r.board] ?? r.board),
          el('td', '', `${seconds(r.kicad as number)}\u00a0s`),
          el('td', 'tip-kelvin', `${seconds(r.kelvin)}\u00a0s`),
        );
        table.append(line);
      }
      out.push(table);
    } else {
      out.push(
        el('p', 'tip-job', names[o.id] ?? o.id),
        el('p', '', `${done.length} ${c.tip.runs}. ${c.tip.range.replace('{min}', gain(o.min)).replace('{max}', gain(o.max))}`),
      );
    }
    for (const r of runs) if (r.ratio === null) out.push(el('p', 'tip-note', c.failed[unfinished.indexOf(r)]));
    return out;
  };

  const buttons = ops.map((o, i) => {
    const b = row('ev-row', o.y, names[o.id] ?? o.id, rounded(o.max), o.x, o.max / plot.max) as HTMLButtonElement;
    b.type = 'button';
    b.dataset.row = String(i);
    list.append(b);
    return b;
  });

  let opening = 0;
  let closing = 0;
  let warmUntil = 0;

  const hide = () => {
    window.clearTimeout(opening);
    tip.hidden = true;
    for (const b of buttons) b.classList.remove('is-open');
  };

  const show = (i: number) => {
    tip.replaceChildren(...detail(i));
    tip.hidden = false;
    for (const b of buttons) b.classList.toggle('is-open', b === buttons[i]);
    tip.style.left = '0px';
    tip.style.top = '0px';
    const s = stage.getBoundingClientRect();
    const r = buttons[i].getBoundingClientRect();
    const fit = (x: number, edge: number, size: number) => Math.max(edge, Math.min(x, size - edge));
    const side = s.width >= 900;
    const left = side ? ((plot.zero - 10) / 1600) * s.width : r.left - s.left;
    const top = r.bottom - s.top + 6;
    tip.style.left = `${fit(left, 0, s.width - tip.offsetWidth)}px`;
    tip.style.top = `${fit(top, 4, s.height - tip.offsetHeight)}px`;
    tip.style.transformOrigin = '0% 0%';
  };

  const enter = (i: number) => {
    window.clearTimeout(opening);
    window.clearTimeout(closing);
    const instant = !tip.hidden || performance.now() < warmUntil;
    tip.toggleAttribute('data-instant', instant);
    if (instant) show(i);
    else opening = window.setTimeout(() => show(i), INTENT_MS);
  };

  const leave = () => {
    window.clearTimeout(opening);
    closing = window.setTimeout(() => {
      if (!tip.hidden) warmUntil = performance.now() + WARM_MS;
      hide();
    }, LINGER_MS);
  };

  buttons.forEach((b, i) => {
    b.addEventListener('pointerenter', (e) => {
      if (e.pointerType === 'mouse') enter(i);
    });
    b.addEventListener('pointerleave', (e) => {
      if (e.pointerType === 'mouse') leave();
    });
    b.addEventListener('focus', () => {
      window.clearTimeout(closing);
      tip.setAttribute('data-instant', '');
      show(i);
    });
    b.addEventListener('blur', hide);
    b.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') return hide();
      const next = e.key === 'ArrowDown' ? i + 1 : e.key === 'ArrowUp' ? i - 1 : -1;
      if (next < 0 || next >= buttons.length) return;
      e.preventDefault();
      buttons[next].focus();
    });
  });

  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') hide();
  });

  stage.append(caption, list, tip);
}
