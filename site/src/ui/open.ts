import copy from '../content/copy.json';
import { el, link, rich, svg, DEVIATIONS, REPO, SPONSOR } from './dom';
import { icon, ICONS } from './os-icons';
import { section, T, X0 } from './stage';

const HREFS = [REPO, `${REPO}/blob/main/docs/plans/2026-11-16-agent-native-eda.md`, DEVIATIONS, SPONSOR];

export function buildOpen(): HTMLElement {
  const { sec, stage, place } = section('open', 'open', 560);
  const c = copy.open;

  const heading = place(el('h2', 'h2 m0', c.h2), { x: X0, y: 96, w: 1200, fs: T.title });
  const sub = place(rich(el('p', 'sub m0'), c.sub), { x: X0, y: 180, w: 640, fs: T.lead });
  const sponsor = place(el('p', 'sponsor', c.sponsor), { x: X0, y: 276, w: 760, fs: T.body });

  const actions = place(el('div', 'open-actions'), { x: X0, y: 336, fs: T.body });
  const [source, architecture, deviations, support] = c.links.map((name, i) => link('open-link', HREFS[i], name));
  source.className = 'btn btn--lg btn--primary';
  support.className = 'btn btn--lg btn--secondary open-sponsor';
  support.prepend(svg(icon(ICONS.heart)));
  const buttons = el('div', 'open-buttons');
  buttons.append(source, support);
  actions.append(buttons, architecture, deviations);

  stage.append(heading, sub, sponsor, actions);
  return sec;
}
