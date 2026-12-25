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
  // Nothing moves while it is out of sight.
  new IntersectionObserver(([entry]) => stage.toggleAttribute('data-away', !entry.isIntersecting)).observe(stage);
}
