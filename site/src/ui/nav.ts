import copy from '../content/copy.json';
import wordmarkRaw from '../../public/brand/wordmark-banner.svg?raw';
import { el, link, svg, REPO, SPONSOR } from './dom';
import { ICONS } from './os-icons';
import { release } from './release';

const SVG_NS = 'http://www.w3.org/2000/svg';

function wordmark(): SVGSVGElement {
  const path = wordmarkRaw.match(/<path\b[^>]*>/)?.[0] ?? '';
  const d = path.match(/\sd="([^"]+)"/)?.[1] ?? '';
  const transform = path.match(/transform="([^"]+)"/)?.[1] ?? '';
  const root = document.createElementNS(SVG_NS, 'svg');
  root.setAttribute('viewBox', '360 72 560 116');
  root.setAttribute('height', '26');
  root.setAttribute('width', String(Math.round((26 * 560) / 116)));
  root.setAttribute('aria-hidden', 'true');
  root.setAttribute('focusable', 'false');
  const p = document.createElementNS(SVG_NS, 'path');
  p.setAttribute('transform', transform);
  p.setAttribute('fill', '#c9744a');
  p.setAttribute('fill-rule', 'evenodd');
  p.setAttribute('d', d);
  root.append(p);
  return root;
}

const STARS_SHOWN_FROM = 50;
const compact = new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 });

const line = (d: string): string =>
  `<svg class="ico ico--line" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="${d}"/></svg>`;

function star(): HTMLAnchorElement {
  const a = link('nav-pill nav-star', REPO, '');
  const count = el('span', '', '');
  const stars = el('span', 'nav-count');
  stars.append(count);
  a.append(svg(line(ICONS.star)), el('span', 'nav-pill-name', copy.nav.github), stars);
  void release().then((r) => {
    if (r?.stars == null || r.stars < STARS_SHOWN_FROM) return;
    count.textContent = compact.format(r.stars).toLowerCase();
    a.setAttribute('aria-label', `${copy.nav.github}, ${count.textContent}`);
    stars.classList.add('is-here');
  });
  return a;
}

function sponsor(): HTMLAnchorElement {
  const a = link('nav-pill nav-heart', SPONSOR, '');
  a.append(svg(line(ICONS.heart)), el('span', 'nav-pill-name', copy.nav.sponsor));
  return a;
}

let lastY = 0;

export function buildNav(): HTMLElement {
  const header = el('header');
  header.id = 'nav';

  const mark = link('nav-mark', '#top', '');
  mark.id = 'nav-mark';
  mark.setAttribute('aria-label', 'Kelvin');
  mark.append(wordmark());

  const nav = el('nav', 'nav-links');
  nav.setAttribute('aria-label', 'Sections');
  copy.nav.links.forEach((name, i) => nav.append(link('', `#${copy.nav.targets[i]}`, name)));

  const cta = link('btn btn--primary btn--sm', '#download', copy.nav.cta);
  const actions = el('div', 'nav-actions');
  actions.append(star(), sponsor(), cta);
  header.append(link('sr-only', '#top', 'Skip to content'), mark, nav, actions);

  let jumping = 0;
  header.addEventListener('click', (e) => {
    if (!(e.target as Element).closest('a[href^="#"]')) return;
    header.classList.remove('is-hidden');
    clearTimeout(jumping);
    const end = () => {
      clearTimeout(jumping);
      jumping = 0;
      lastY = scrollY;
    };
    jumping = window.setTimeout(end, 1500);
    addEventListener('scrollend', end, { once: true });
  });

  let queued = false;
  const update = () => {
    queued = false;
    header.classList.toggle('is-scrolled', window.scrollY > 40);
    const y = window.scrollY;
    if (!jumping && Math.abs(y - lastY) > 6) {
      header.classList.toggle('is-hidden', y > lastY && y > 240);
      lastY = y;
    }
  };
  window.addEventListener(
    'scroll',
    () => {
      if (queued) return;
      queued = true;
      requestAnimationFrame(update);
    },
    { passive: true },
  );
  update();
  return header;
}
