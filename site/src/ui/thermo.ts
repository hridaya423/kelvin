export function watchSections(): void {
  let sections: Element[] = [];
  let links: Element[] = [];
  let queued = false;
  const update = () => {
    queued = false;
    if (!sections.length) {
      sections = [...document.querySelectorAll('main > section')];
      links = [...document.querySelectorAll('.nav-links a')];
    }
    const mid = window.innerHeight / 2;
    for (const sec of sections) {
      const r = sec.getBoundingClientRect();
      if (r.top > mid || r.bottom <= mid) continue;
      for (const a of links) {
        if (a.getAttribute('href') === `#${sec.id}`) a.setAttribute('aria-current', 'true');
        else a.removeAttribute('aria-current');
      }
    }
  };
  window.addEventListener(
    'scroll',
    () => {
      if (queued) return;
      queued = true;
      requestAnimationFrame(update);
    },
    { passive: true },
  );
  update();
}
