import gsap from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';
import copy from '../content/copy.json';
import { el } from './dom';
import { crossfade, preload } from './shot';
import { section, T, X0 } from './stage';

const SHOTS = ['board', 'schematic', 'gerber', '3d', 'footprint', 'symbol'];

gsap.registerPlugin(ScrollTrigger);

export function pinViews(sec: HTMLElement): void {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  const stage = sec.querySelector<HTMLElement>('.stage')!;
  const tablist = sec.querySelector<HTMLElement>('.tabs')!;
  const heading = sec.querySelector<HTMLElement>('h2')!;
  const foot = sec.querySelector<HTMLElement>('.view-foot')!;
  const count = sec.querySelectorAll('.tab').length;
  gsap.matchMedia().add('(min-width: 900px) and (orientation: landscape)', () => {
    const bottom = () => foot.offsetTop + foot.offsetHeight;
    if (bottom() - heading.offsetTop > innerHeight) return;
    const rail = el('span', 'pin-rail');
    const fill = el('i');
    rail.setAttribute('aria-hidden', 'true');
    rail.hidden = true;
    rail.append(fill);
    tablist.append(rail);
    const st = ScrollTrigger.create({
      trigger: stage,
      pin: true,
      anticipatePin: 1,
      invalidateOnRefresh: true,
      refreshPriority: 1,
      start: () => `top+=${Math.round((heading.offsetTop + bottom()) / 2)} center`,
      end: () => `+=${Math.round(innerHeight * 1.3)}`,
      onToggle: (s) => {
        rail.hidden = !s.isActive;
      },
      onUpdate: (s) => {
        fill.style.transform = `scaleX(${s.progress})`;
        sec.dispatchEvent(new CustomEvent('kelvin:view', { detail: Math.min(count - 1, Math.floor(s.progress * count)) }));
      },
    });
    const pick = (e: Event) => {
      const i = (e as CustomEvent<number>).detail;
      scrollTo({ top: st.start + ((i + 0.5) / count) * (st.end - st.start), behavior: 'instant' });
    };
    sec.addEventListener('kelvin:pick', pick);
    return () => {
      sec.removeEventListener('kelvin:pick', pick);
      rail.remove();
    };
  });
}

export function buildViews(): HTMLElement {
  const { sec, stage, place } = section('views', 'views', 1080);
  const c = copy.views;

  const heading = place(el('h2', 'h2 m0', c.h2), { x: X0, y: 96, w: 1360, fs: T.title });
  const sub = place(el('p', 'sub m0', c.sub), { x: X0, y: 174, w: 1360, fs: T.lead });

  const tablist = place(el('div', 'tabs'), { x: 800, y: 228, fs: T.body, align: 'c' });
  tablist.setAttribute('role', 'tablist');
  tablist.setAttribute('aria-label', c.h2);

  const win = place(el('div', 'window tile'), { x: 336, y: 282, w: 928, fs: T.body });
  win.setAttribute('role', 'tabpanel');
  const show = crossfade(win);

  const foot = place(el('div', 'view-foot'), { x: 336, y: 880, w: 928, fs: T.body });
  const caption = el('p', 'caption');
  caption.setAttribute('aria-live', 'polite');
  foot.append(caption, el('p', 'view-stat', c.stat));

  const tabs = c.tabs.map((t, i) => {
    const b = el('button', 'tab', t.name);
    b.type = 'button';
    b.id = `tab-${i}`;
    b.setAttribute('role', 'tab');
    b.setAttribute('aria-controls', 'views-panel');
    tablist.append(b);
    return b;
  });
  win.id = 'views-panel';

  const ink = el('span', 'tab-ink');
  ink.setAttribute('aria-hidden', 'true');
  tablist.append(ink);
  let current = 0;
  const underline = () => {
    const tab = tabs[current];
    const y = tab.offsetTop + tab.offsetHeight - tablist.clientHeight;
    ink.style.transform = `translate(${tab.offsetLeft}px, ${y}px) scaleX(${tab.offsetWidth / 100})`;
  };
  const resized = new ResizeObserver(() => {
    ink.style.transition = 'none';
    underline();
    void ink.offsetWidth;
    ink.style.transition = '';
  });
  for (const node of [tablist, ...tabs]) resized.observe(node);

  const select = (i: number, focus = false) => {
    current = i;
    if (focus) ink.style.transition = 'none';
    underline();
    if (focus) {
      void ink.offsetWidth;
      ink.style.transition = '';
    }
    win.classList.toggle('is-snap', focus);
    tabs.forEach((b, j) => {
      b.setAttribute('aria-selected', String(j === i));
      b.tabIndex = j === i ? 0 : -1;
    });
    if (focus) tabs[i].focus();
    const tab = c.tabs[i];
    caption.textContent = tab.caption;
    win.setAttribute('aria-labelledby', `tab-${i}`);
    show(SHOTS[i], `${tab.name}: ${tab.caption}`);
  };

  tablist.addEventListener('keydown', (e) => {
    const i = tabs.indexOf(document.activeElement as HTMLButtonElement);
    if (i < 0) return;
    let next = -1;
    if (e.key === 'ArrowRight') next = (i + 1) % tabs.length;
    else if (e.key === 'ArrowLeft') next = (i - 1 + tabs.length) % tabs.length;
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = tabs.length - 1;
    if (next < 0) return;
    e.preventDefault();
    select(next, true);
    pick(next);
  });
  const pick = (i: number) => sec.dispatchEvent(new CustomEvent('kelvin:pick', { detail: i }));
  tabs.forEach((b, i) =>
    b.addEventListener('click', () => {
      select(i);
      pick(i);
    }),
  );
  sec.addEventListener('kelvin:view', (e) => {
    const i = (e as CustomEvent<number>).detail;
    if (i !== current) select(i);
  });

  select(0);
  preload(win, SHOTS);
  stage.append(heading, sub, tablist, win, foot);
  return sec;
}
