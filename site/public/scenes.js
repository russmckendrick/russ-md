// Chooses what is behind the top of the home page, at random and not the same twice
// running. It runs where the scenes end, so the page is first drawn with the one chosen.
{
  const stage = document.querySelector('.stage');
  const scenes = [...stage.children];
  let last;
  try { last = sessionStorage.getItem('backdrop'); } catch {}
  const others = scenes.filter((_, i) => String(i) !== last);
  const chosen = others[Math.floor(Math.random() * others.length)];
  for (const scene of scenes) scene.classList.toggle('on', scene === chosen);
  try { sessionStorage.setItem('backdrop', scenes.indexOf(chosen)); } catch {}

  // A closed iPhone Duo has Safari's buttons in a strip at the right, and the screen is wider
  // than the page by that much. Safari fills the strip with one colour unless the page goes on
  // under it, so home.css makes the page wider by --strip. Nothing else has such a strip.
  const root = document.documentElement;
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

  // Nothing moves while it is out of sight.
  new IntersectionObserver(([entry]) => stage.toggleAttribute('data-away', !entry.isIntersecting)).observe(stage);
}
