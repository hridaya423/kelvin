import copy from '../content/copy.json';
import { el, rich, seconds, svg } from './dom';
import { section, T, X0 } from './stage';

const CURSOR =
  '<svg viewBox="0 0 22 22" width="22" height="22" aria-hidden="true"><path d="M3.5 2.2v16.4l4.3-4 2.9 6.4 2.7-1.2-2.9-6.3 5.9-.3z" fill="#1a1815" stroke="#fff" stroke-width="1.4" stroke-linejoin="round"/></svg>';
const CHECK =
  '<svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path pathLength="1" d="M3 8.5l3.2 3L13 4.5"/></svg>';
export function buildAgents(): HTMLElement {
  const { sec, stage, place } = section('agents', 'agents', 830);
  const c = copy.agents;

  const heading = place(el('h2', 'h2 m0', c.h2), { x: X0, y: 96, w: 1000, fs: T.title });
  const sub = place(rich(el('p', 'sub m0'), c.sub), { x: X0, y: 184, w: 580, fs: T.lead });

  const stats = place(el('ul', 'agent-stats'), { x: X0, y: 322, fs: T.small });
  for (const st of c.stats) {
    const li = el('li');
    const fig = el('strong', 'agent-fig', st.value);
    if (st.unit) fig.append(el('span', 'times', st.unit));
    li.append(fig, rich(el('span', 'agent-label'), st.label));
    stats.append(li);
  }

  const task = place(el('div', 'tile task'), { x: 712, y: 276, w: 470, fs: T.body });
  const steps = el('ol', 'task-steps');
  for (const text of c.scene.steps) {
    const li = el('li', 'task-step');
    const mark = el('span', 'task-mark');
    mark.append(svg(CHECK));
    li.append(mark, text);
    steps.append(li);
  }
  task.append(el('p', 'task-prompt', c.scene.prompt), steps);

  const cursor = place(el('div', 'cursor'), { x: 856, y: 500, fs: T.small });
  cursor.id = 'agent-cursor';
  cursor.setAttribute('aria-hidden', 'true');
  cursor.append(svg(CURSOR), el('span', 'cursor-tag', 'Agent'));

  const clients = place(el('p', 'agent-clients', c.clients), { x: X0, y: 448, w: 560, fs: T.body });

  const term = place(el('div', 'tile terminal agent-term'), { x: X0, y: 504, w: 560, fs: T.small });
  for (const line of c.lines) {
    const [bin, ...rest] = line.cmd.split(' ');
    const cmd = el('span', 'agent-cmd');
    cmd.append('$ ', el('b', '', bin), ` ${rest.join(' ')}`);
    const run = el('p', 'agent-run');
    run.dataset.side = line.side;
    run.append(cmd, el('span', 'agent-time', `${seconds(line.s)}\u00a0s`));
    term.append(run);
  }
  const cli = place(rich(el('p', 'note'), c.cli), { x: X0, y: 598, w: 560, fs: T.small });

  stage.append(heading, sub, stats, task, cursor, clients, term, cli);
  return sec;
}
