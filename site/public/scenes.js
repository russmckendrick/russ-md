{
  // Choose before the drawing is parsed. Storage is optional in private windows.
  const root = document.documentElement;
  const variants = ['contour', 'tide', 'prism'];
  let previous;
  try { previous = sessionStorage.getItem('lastHeader'); } catch {}
  const choices = variants.filter(name => name !== previous);
  const variant = choices[Math.floor(Math.random() * choices.length)];
  root.dataset.variant = variant;
  try { sessionStorage.setItem('lastHeader', variant); } catch {}

  // A closed iPhone Duo has Safari's buttons in a strip at the right, and the screen is wider
  // than the page by that much. Safari fills the strip with one colour unless the page goes on
  // under it, so home.css makes the page wider by --strip. Nothing else has such a strip.
  const meta = document.querySelector('meta[name=viewport]');
  const whole = meta.content;
  const fit = () => {
    const beside = /iPhone/.test(navigator.userAgent) ? Math.round(screen.width - root.clientWidth) : 0;
    const strip = beside >= 40 && beside <= 120 ? beside : 0;
    root.classList.toggle('beside', strip > 0);
    root.style.setProperty('--strip', `${strip}px`);
    const wanted = strip ? 'width=device-width, initial-scale=1' : whole;
    if (meta.content !== wanted) meta.content = wanted;
  };
  fit();
  addEventListener('resize', fit);
  // Somebody who has zoomed in has to be able to move about.
  visualViewport?.addEventListener('resize', () => root.classList.toggle('zoomed', visualViewport.scale > 1.01));

  const observer = new IntersectionObserver(entries => {
    for (const entry of entries) entry.target.toggleAttribute('data-away', !entry.isIntersecting);
  });
  document.addEventListener('DOMContentLoaded', () => {
    document.querySelectorAll('.field').forEach(field => observer.observe(field));
  });
}
