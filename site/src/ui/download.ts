import copy from '../content/copy.json';
import { el, link, svg, RELEASES, REPO, SPONSOR } from './dom';
import { icon, ICONS, OS_ICONS } from './os-icons';
import { detectOs, downloadUrl, type Os } from './release';
import { section, T } from './stage';

const MORE = [
  { href: REPO, icon: ICONS.star },
  { href: RELEASES, icon: ICONS.doc },
  { href: SPONSOR, icon: ICONS.heart },
];

const osKey = (name: string) => name.toLowerCase() as Os;

export function buildDownload(): HTMLElement {
  const { sec, stage, place } = section('download', 'download');
  const c = copy.download;
  const notes = c.notes as Partial<Record<Os, string>>;

  const heading = place(el('h2', 'h2 m0 dl-h2', c.h2), { x: 800, y: 590, w: 1360, fs: T.title, align: 'c' });

  const os = detectOs();
  let primary = c.platforms.findIndex((p) => osKey(p.os) === os);
  if (primary < 0) primary = 0;

  const note = el('p', 'dl-note');
  const showNote = (key: Os | null) => {
    const text = key ? notes[key] : undefined;
    note.textContent = text ?? '';
    note.hidden = !text;
  };

  const row = el('div', 'dl-row');
  c.platforms.forEach((p, i) => {
    const key = osKey(p.os);
    const a = link(`btn dl ${i === primary ? 'btn--primary' : 'btn--secondary'}`, downloadUrl(p.file), '');
    const text = el('span', 'dl-text');
    text.append(el('strong', '', p.os), el('small', '', p.detail));
    a.append(svg(icon(OS_ICONS[key])), text);
    a.addEventListener('pointerenter', (e) => {
      if (e.pointerType === 'mouse') showNote(key);
    });
    a.addEventListener('focus', () => showNote(key));
    a.addEventListener('click', () => showNote(key));
    row.append(a);
  });
  showNote(os);

  const more = el('div', 'dl-more');
  c.more.forEach((name, i) => {
    const a = link('dl-link', MORE[i].href, '');
    a.append(svg(icon(MORE[i].icon)), name);
    more.append(a);
  });

  const stack = place(el('div', 'dl-stack'), { x: 800, y: 706, w: 1100, fs: T.body, align: 'c' });
  stack.append(row, more, note);
  stage.append(heading, stack);

  return sec;
}
