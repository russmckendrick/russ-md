const appearance = document.querySelector('.appearance');
const modes = ['System', 'Light', 'Dark'];
function showMode(index) {
  const current = modes[index];
  const next = (index + 1) % modes.length;
  document.documentElement.dataset.theme = current.toLowerCase();
  appearance.title = current + ' · Switch to ' + modes[next];
  appearance.setAttribute('aria-label', 'Appearance, ' + appearance.title);
  appearance.hidden = false;
  appearance.onclick = () => {
    showMode(next);
    try { sessionStorage.setItem('appearance', modes[next]); } catch {}
  };
}
let saved;
try { saved = sessionStorage.getItem('appearance'); } catch {}
showMode(Math.max(0, modes.indexOf(saved)));
