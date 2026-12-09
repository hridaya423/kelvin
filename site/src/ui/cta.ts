import copy from '../content/copy.json';
import { el, link, svg } from './dom';
import { icon, OS_ICONS } from './os-icons';
import { detectOs, downloadUrl } from './release';

export function heroCta(): HTMLElement {
  const c = copy.hero;
  const os = detectOs();
  const platform = copy.download.platforms.find((p) => p.os.toLowerCase() === os);

  const primary = platform
    ? link('btn btn--primary btn--lg hero-dl', downloadUrl(platform.file), '')
    : link('btn btn--primary btn--lg', '#download', c.cta_primary);
  if (os && platform) primary.append(svg(icon(OS_ICONS[os])), c.cta_os.replace('{os}', platform.os));

  const cta = el('div', 'hero-cta');
  cta.append(primary);
  return cta;
}
