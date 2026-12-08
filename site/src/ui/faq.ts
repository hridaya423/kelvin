import copy from '../content/copy.json';
import { el, rich } from './dom';

export function buildFaq(): HTMLElement {
  const c = copy.faq;
  const sec = el('section', 'sec faq');
  sec.id = 'faq';
  const column = el('div', 'faq-col');
  column.append(el('h2', 'h2', c.h2));
  for (const item of c.items) {
    const details = el('details');
    details.append(el('summary', '', item.q), rich(el('p'), item.a));
    column.append(details);
  }
  sec.append(column);
  return sec;
}
