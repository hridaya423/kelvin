import copy from '../content/copy.json';
import { el, link, rich, seconds, times, SCOREBOARD } from './dom';
import { mountEvery } from './every';
import { section, T, X0 } from './stage';

const HEIGHT = 1000;
const ROW0 = 266;
const PITCH = 98;
const SPAN = 380;
const MULT_X = 748;
const FOOT_Y = 868;
const BAR_S = 1.4;
const barEnd = (share: number) => X0 + Math.max(share * SPAN, 5) + 12;

export function buildSpeed(): HTMLElement {
  const { sec, stage, place } = section('speed', 'speed', HEIGHT);
  const c = copy.speed;

  stage.append(
    place(el('h2', 'h2 m0', c.h2), { x: X0, y: 96, w: 1360, fs: T.title }),
    place(el('p', 'col-cap m0', c.race_caption), { x: X0, y: 204, w: 600, fs: T.body }),
  );

  c.rows.forEach((r, i) => {
    const y0 = ROW0 + i * PITCH;
    const row = el('div', 'speed-row');
    row.dataset.row = String(i);

    const cap = place(el('p', 'cap', r.job), { x: X0, y: y0 - 4, fs: T.small });
    cap.dataset.row = String(i);

    const kelvin = place(el('p', 'lab lab--kelvin'), { x: barEnd(r.kelvin / r.kicad), y: y0 + 57, fs: T.small, vc: true });
    kelvin.dataset.row = String(i);
    const kBar = el('i', 'mbar');
    kBar.style.setProperty('--p', String(r.kelvin / r.kicad));
    kBar.style.setProperty('--d', `${((BAR_S * r.kelvin) / r.kicad).toFixed(3)}s`);
    kelvin.append(kBar, label('Kelvin', r.kelvin));

    const kicad = place(el('p', 'lab lab--kicad'), { x: barEnd(1), y: y0 + 33, fs: T.small, vc: true });
    kicad.dataset.row = String(i);
    const cBar = el('i', 'mbar');
    cBar.style.setProperty('--p', '1');
    cBar.style.setProperty('--d', `${BAR_S}s`);
    kicad.append(cBar, label('KiCad 10', r.kicad));

    const mult = place(times(el('p', 'mult'), r.times), { x: MULT_X, y: y0 + 45, fs: T.figure, vc: true, align: 'r' });
    mult.dataset.row = String(i);

    row.append(cap, kicad, kelvin, mult);
    stage.append(row);
  });

  const foot = place(el('p', 'foot'), { x: X0, y: FOOT_Y, w: 600, fs: T.small });
  rich(foot, `${c.footnote} `).append(link('foot-link', SCOREBOARD, c.link));
  stage.append(foot);

  mountEvery(stage, place);

  if (matchMedia('(max-width: 899px), (orientation: portrait)').matches && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
    sec.classList.add('is-bars');
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (e.intersectionRatio < 0.6) continue;
          e.target.classList.add('is-go');
          io.unobserve(e.target);
        }
      },
      { threshold: 0.6 },
    );
    for (const row of stage.querySelectorAll('.speed-row')) io.observe(row);
  }
  return sec;
}

function label(name: string, v: number): HTMLElement {
  const t = el('span', 't', seconds(v));
  t.dataset.value = String(v);
  const fig = el('span', 'lab-fig');
  fig.append(t, ' s');
  const text = el('span');
  text.append(name, fig);
  return text;
}
