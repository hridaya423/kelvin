import copy from '../content/copy.json';
import data from '../content/palette.json';
import { el, rich } from './dom';
import { match } from './match';
import { section, T, X0 } from './stage';

const ROWS = 7;
const MIN_ROWS = 3;
const APPLE = /mac|iphone|ipad|ipod/i.test(navigator.userAgent);
const CAPS: Record<string, string> = {
  mod: APPLE ? '⌘' : 'Ctrl',
  alt: APPLE ? '⌥' : 'Alt',
  shift: APPLE ? '⇧' : 'Shift',
  comma: ',',
  period: '.',
  backslash: '\\',
};
const cap = (part: string) => CAPS[part] ?? part[0].toUpperCase() + part.slice(1);

const SEARCH =
  '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" aria-hidden="true"><circle cx="7" cy="7" r="4.5"/><path d="M10.5 10.5L14 14"/></svg>';

interface Item {
  name: string;
  group: string;
  caps: string[];
  meta: string;
  word?: string;
}

const ITEMS: Item[] = [
  ...data.commands.map((c) => ({
    name: c.name.replace('...', '…'),
    group: c.group,
    caps: c.keys ? c.keys.split('+').map(cap) : [],
    meta: '',
    word: 'word' in c ? c.word : undefined,
  })),
  ...data.parts.map((p) => ({ name: `${p.reference} ${p.value}`, group: 'Parts', caps: [], meta: p.footprint })),
];

function search(query: string): number[] {
  const found: [number, number][] = [];
  ITEMS.forEach((item, i) => {
    const word = item.word ? match(query, item.word) : null;
    const scores = [match(query, item.name), word === null ? null : word + 20].filter((s) => s !== null);
    if (scores.length) found.push([Math.max(...scores), i]);
  });
  return found
    .sort((a, b) => b[0] - a[0] || a[1] - b[1])
    .slice(0, ROWS)
    .map(([, i]) => i);
}

function emptyRow(query: string): HTMLElement {
  const p = el('p', 'pal-empty', `Nothing matches “${query}”. `);
  return rich(p, 'Try drc or r1.');
}

export function buildPalette(): HTMLElement {
  const { sec, stage, place } = section('palette', 'palette', 850);
  const c = copy.palette;

  const heading = place(el('h2', 'h2 m0', c.h2), { x: X0, y: 96, w: 1000, fs: T.title });
  const sub = place(el('p', 'sub m0', c.sub), { x: X0, y: 184, w: 640, fs: T.lead });

  const box = place(el('div', 'pal'), { x: 800, y: 290, w: 640, fs: T.small, align: 'c' });
  const card = el('div', 'pal-card');
  const field = el('label', 'pal-field');
  const icon = el('span', 'pal-icon');
  icon.innerHTML = SEARCH;
  const input = el('input', 'pal-input');
  input.type = 'text';
  input.placeholder = c.placeholder;
  input.autocomplete = 'off';
  input.spellcheck = false;
  input.setAttribute('role', 'combobox');
  input.setAttribute('aria-label', c.placeholder);
  input.setAttribute('aria-controls', 'pal-list');
  input.setAttribute('aria-expanded', 'true');
  const entry = el('span', 'pal-entry');
  const ghost = el('span', 'pal-ghost');
  ghost.setAttribute('aria-hidden', 'true');
  entry.append(input, ghost);
  field.append(icon, entry, el('kbd', 'pal-cap', APPLE ? '⌘ K' : 'Ctrl K'));

  const list = el('div', 'pal-list');
  list.id = 'pal-list';
  list.setAttribute('role', 'listbox');
  list.setAttribute('aria-label', c.h2);
  card.append(field, list);
  box.append(card);

  let shown: number[] = [];
  let options: HTMLElement[] = [];
  let selected = 0;

  const select = (i: number) => {
    selected = i;
    options.forEach((o, j) => o.setAttribute('aria-selected', String(j === i)));
    if (options[i]) input.setAttribute('aria-activedescendant', options[i].id);
    else input.removeAttribute('aria-activedescendant');
  };

  const run = (i: number) => {
    const index = shown[i];
    if (index === undefined) return;
    select(i);
    options[i].animate([{ backgroundColor: 'rgba(176, 84, 32, 0.24)' }, { backgroundColor: 'rgba(26, 24, 21, 0.06)' }], {
      duration: 320,
      easing: 'cubic-bezier(0.23, 1, 0.32, 1)',
    });
    window.dispatchEvent(new CustomEvent('kelvin:fire', { detail: { slab: 'palette', group: 1 + (index % 8) } }));
  };

  const render = (glide = false) => {
    shown = search(input.value);
    ghost.textContent = input.value;
    card.classList.toggle('is-glide', glide);
    card.style.setProperty('--rows', String(Math.max(MIN_ROWS, shown.length)));
    options = shown.map((index, i) => {
      const item = ITEMS[index];
      const row = el('div', 'pal-row');
      row.id = `pal-${index}`;
      row.setAttribute('role', 'option');
      const end = el('span', 'pal-end', item.meta);
      for (const key of item.caps) end.append(el('kbd', 'pal-cap', key));
      row.append(el('span', 'pal-name', item.name), el('span', 'pal-group', item.group), end);
      row.addEventListener('pointermove', () => select(i));
      row.addEventListener('mousedown', (e) => e.preventDefault());
      row.addEventListener('click', () => run(i));
      return row;
    });
    list.replaceChildren(...(options.length ? options : [emptyRow(input.value)]));
    select(0);
  };

  input.addEventListener('input', () => render());
  input.addEventListener('keydown', (e) => {
    const move = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    if (move && options.length) {
      e.preventDefault();
      select((selected + move + options.length) % options.length);
    } else if (e.key === 'Enter') {
      run(selected);
    } else if (e.key === 'Escape') {
      if (!input.value) return input.blur();
      input.value = '';
      render();
    }
  });
  render();
  window.addEventListener('keydown', (e) => {
    if (!(e.metaKey || e.ctrlKey) || e.key.toLowerCase() !== 'k') return;
    const r = box.getBoundingClientRect();
    if (r.bottom < 0 || r.top > innerHeight) return;
    e.preventDefault();
    input.focus({ preventScroll: true });
  });

  const DEMO = 'drc';
  let demo = 0;
  const stopDemo = () => {
    if (!demo) return;
    window.clearTimeout(demo);
    demo = 0;
    box.classList.remove('is-demo');
  };
  const type = (n: number) => {
    input.value = DEMO.slice(0, n);
    render(true);
    if (n < DEMO.length) {
      demo = window.setTimeout(() => type(n + 1), n === 1 ? 190 : 120);
      return;
    }
    demo = window.setTimeout(() => {
      run(0);
      demo = window.setTimeout(() => {
        input.value = '';
        render(true);
        stopDemo();
      }, 1700);
    }, 520);
  };
  const cancel = () => {
    if (!demo) return;
    stopDemo();
    input.value = '';
    render();
  };
  input.addEventListener('focus', cancel);
  box.addEventListener('pointerdown', cancel);
  if (!window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
    const seen = new IntersectionObserver(
      (entries) => {
        if (!entries.some((e) => e.isIntersecting)) return;
        seen.disconnect();
        if (document.activeElement === input || input.value) return;
        box.classList.add('is-demo');
        demo = window.setTimeout(() => type(1), 700);
      },
      { threshold: 0.8 },
    );
    seen.observe(box);
  }

  stage.append(heading, sub, box);
  return sec;
}
