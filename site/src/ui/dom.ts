export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  cls?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text !== undefined) node.textContent = text;
  return node;
}

const TERMS = /(kelvin mcp(?: --attach)?|kelvin(?= command| CLI)|kicad-cli|docs\/deviations\.md|progress\.md|\bdrc\b|\br1\b)|i9-13900K|push-and-shove|re-save|GPL-3\.0-or-later/g;

export function rich<T extends HTMLElement>(node: T, text: string): T {
  let at = 0;
  for (const m of text.matchAll(TERMS)) {
    node.append(text.slice(at, m.index), m[1] ? el('code', '', m[0]) : el('span', 'nowrap', m[0]));
    at = m.index + m[0].length;
  }
  node.append(text.slice(at));
  return node;
}

export function times<T extends HTMLElement>(node: T, value: string | number): T {
  node.append(String(value), el('span', 'times', '×'));
  return node;
}

export function link(cls: string, href: string, text: string): HTMLAnchorElement {
  const a = el('a', cls, text);
  a.href = href;
  return a;
}

export function svg(markup: string): SVGElement {
  const tpl = document.createElement('template');
  tpl.innerHTML = markup.trim();
  return tpl.content.firstElementChild as SVGElement;
}

export const REPO = 'https://github.com/hridaya423/kelvin';
export const RELEASES = `${REPO}/releases`;
export const SCOREBOARD = `${REPO}/blob/main/docs/speed/scoreboard.md`;
export const DEVIATIONS = `${REPO}/blob/main/docs/deviations.md`;
export const SPONSOR = 'https://github.com/sponsors/hridaya423';

export const seconds = (v: number): string => (v >= 10 ? v.toFixed(1) : v.toFixed(2));
