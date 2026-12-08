import { el } from './dom';

const W = 1600;

export const X0 = 120;
export const T = { display: 96, title: 60, figure: 40, lead: 22, body: 18, small: 15 } as const;

export interface Pos {
  x: number;
  y: number;
  fs: number;
  w?: number;
  align?: 'l' | 'c' | 'r';
  vc?: boolean;
}

export type Place = <T extends HTMLElement>(node: T, pos: Pos) => T;

const pct = (n: number) => `${Math.round(n * 1e4) / 1e4}%`;

export function placer(height: number): Place {
  return (node, { x, y, fs, w, align = 'l', vc = false }) => {
    const s = node.style;
    node.classList.add('abs');
    s.setProperty('--t', pct((y / height) * 100));
    s.setProperty('--fs', String(fs));
    if (align === 'r') s.setProperty('--r', pct(((W - x) / W) * 100));
    else s.setProperty('--l', pct((x / W) * 100));
    if (align === 'c') {
      s.setProperty('--tx', '-50%');
      node.classList.add('is-c');
    }
    if (vc) s.setProperty('--ty', '-50%');
    if (w !== undefined) s.setProperty('--w', pct((w / W) * 100));
    return node;
  };
}

export interface Section {
  sec: HTMLElement;
  stage: HTMLDivElement;
  place: Place;
}

export function section(id: string, slab: string, height = 900): Section {
  const sec = el('section', 'sec');
  sec.id = id;
  const stage = el('div', id === 'top' ? 'stage stage--hero' : 'stage');
  stage.style.setProperty('--h', String(height));
  const canvas = el('canvas', 'slab');
  canvas.dataset.slab = slab;
  canvas.setAttribute('aria-hidden', 'true');
  stage.append(canvas);
  sec.append(stage);
  return { sec, stage, place: placer(height) };
}
