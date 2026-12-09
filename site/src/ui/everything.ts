import copy from '../content/copy.json';
import { el } from './dom';
import { section, T, X0 } from './stage';

// Forced by the slab shader: rows and the pad follow bake/scenes.py `everything` (centre line 540, pitch 42, pad at 1150 to 1450).
const CENTRE = 540;
const PITCH = 42;

export function buildEverything(): HTMLElement {
  const { sec, stage, place } = section('everything', 'everything', 860);
  const c = copy.everything;

  const heading = place(el('h2', 'h2 m0', c.h2), { x: X0, y: 96, w: 1000, fs: T.title });
  const sub = place(el('p', 'sub m0', c.sub), { x: X0, y: 184, w: 860, fs: T.lead });

  const names = [c.native, ...c.importers];
  const sources = el('ul', 'importers');
  const first = CENTRE - ((names.length - 1) / 2) * PITCH;
  names.forEach((name, i) => {
    sources.append(place(el('li', i === 0 ? 'is-native' : '', name), { x: X0 + 48, y: first + i * PITCH, fs: T.small, vc: true }));
  });

  const target = place(el('p', 'imp-target', 'Kelvin'), { x: 1300, y: CENTRE, fs: T.lead, align: 'c', vc: true });
  target.setAttribute('aria-hidden', 'true');

  stage.append(heading, sub, sources, target);
  return sec;
}
