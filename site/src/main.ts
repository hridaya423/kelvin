import '@fontsource-variable/schibsted-grotesk/wght.css';
import '@fontsource-variable/red-hat-mono/wght.css';
import './styles/tokens.css';
import './styles/base.css';
import './styles/stage.css';
import './styles/sections.css';
import './styles/chapters.css';
import './styles/speed.css';
import './styles/polish.css';
import './styles/cta.css';
import copy from './content/copy.json';
import { buildIntro, initIntro } from './ui/intro';
import { buildNav } from './ui/nav';
import { watchSections } from './ui/thermo';
import { buildHero } from './ui/hero';
import { buildSpeed } from './ui/speed';
import { buildMemory } from './ui/memory';
import { buildAgents } from './ui/agents';
import { buildViews, pinViews } from './ui/views';
import { buildEverything } from './ui/everything';
import { buildPalette } from './ui/palette';
import { buildOpen } from './ui/open';
import { buildFaq } from './ui/faq';
import { buildDownload } from './ui/download';
import { mountSlabs } from './slab';

document.title = copy.meta.title;

const app = document.getElementById('app') as HTMLElement;
const main = document.createElement('main');
main.append(
  buildHero(),
  buildSpeed(),
  buildMemory(),
  buildAgents(),
  buildViews(),
  buildPalette(),
  buildEverything(),
  buildOpen(),
  buildFaq(),
  buildDownload(),
);
const vignette = document.createElement('div');
vignette.className = 'vignette';
vignette.setAttribute('aria-hidden', 'true');
const legal = document.createElement('footer');
legal.className = 'legal';
legal.textContent = copy.legal;
app.replaceChildren(buildIntro(), buildNav(), main, legal, vignette);
watchSections();
pinViews(main.querySelector<HTMLElement>('#views')!);

initIntro();
void mountSlabs();

if (!window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
  const arrive = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        e.target.classList.add('is-in');
        arrive.unobserve(e.target);
      }
    },
    { rootMargin: '0px 0px -18% 0px' },
  );
  for (const sec of main.querySelectorAll('section:not(#top)')) {
    sec.classList.add('will-arrive');
    arrive.observe(sec);
  }
}
