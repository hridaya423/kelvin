import { introWord } from '../slab';
import { el } from './dom';

let ended = false;

export function buildIntro(): HTMLElement {
  const root = el('div');
  root.id = 'intro';
  root.setAttribute('aria-hidden', 'true');
  const canvas = el('canvas', 'slab');
  canvas.dataset.slab = 'intro';
  const skip = el('button', 'skip-intro sr-only', 'Skip intro');
  skip.type = 'button';
  skip.tabIndex = 0;
  skip.addEventListener('click', () => endIntro());
  root.append(canvas);
  document.body.append(skip);
  return root;
}

function land(): void {
  const mark = document.querySelector<SVGSVGElement>('#nav-mark svg');
  const from = introWord();
  if (!mark || !from) return;
  const to = mark.getBoundingClientRect();
  if (to.width === 0) return;
  const twin = mark.cloneNode(true) as SVGSVGElement;
  twin.classList.add('intro-twin');
  twin.style.left = `${to.left}px`;
  twin.style.top = `${to.top}px`;
  twin.style.width = `${to.width}px`;
  twin.style.height = `${to.height}px`;
  document.body.append(twin);
  mark.style.visibility = 'hidden';
  const start = `translate(${from.left - to.left}px, ${from.top - to.top}px) scale(${from.width / to.width})`;
  twin.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 240, easing: 'cubic-bezier(0.23, 1, 0.32, 1)', fill: 'both' });
  twin.querySelector('path')?.animate([{ fill: '#f05c25' }, { fill: '#c9744a' }], {
    duration: 700,
    easing: 'cubic-bezier(0.77, 0, 0.175, 1)',
    fill: 'both',
  });
  const flight = twin.animate([{ transform: start }, { transform: 'none' }], {
    duration: 700,
    easing: 'cubic-bezier(0.23, 1, 0.32, 1)',
    fill: 'both',
  });
  const done = () => {
    mark.style.visibility = '';
    twin.remove();
  };
  flight.finished.then(done, done);
}

export function endIntro(instant = false): void {
  if (ended) return;
  ended = true;
  const root = document.documentElement;
  if (instant) root.classList.add('is-instant');
  else land();
  document.getElementById('intro')?.classList.add('is-done');
  document.querySelector('.skip-intro')?.remove();
  root.classList.add('is-live');
}

export function initIntro(): void {
  const query = new URLSearchParams(location.search);
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  if (reduced || query.has('nointro')) {
    endIntro(true);
    return;
  }
  const done = () => endIntro();
  window.addEventListener('kelvin:intro-done', done);
  for (const type of ['keydown', 'click', 'wheel', 'touchstart'] as const) {
    window.addEventListener(type, () => endIntro(true), { passive: true, once: true });
  }
  window.setTimeout(done, 6000);
}
