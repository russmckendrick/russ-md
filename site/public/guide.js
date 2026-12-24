const toggle = document.querySelector('#contents-toggle');
if (toggle) {
  const nav = document.querySelector('#guide-nav');
  const setOpen = open => toggle.setAttribute('aria-expanded', open);
  toggle.hidden = false;
  toggle.onclick = () => setOpen(toggle.getAttribute('aria-expanded') !== 'true');
  nav.onclick = event => {
    if (event.target.closest('a')) setOpen(false);
  };
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape' && !document.querySelector('dialog[open]') && toggle.getAttribute('aria-expanded') === 'true') {
      setOpen(false);
      toggle.focus();
    }
  });
}
const links = [...document.querySelectorAll('.page-index a[href^="#"]')];
const headings = links.map(link => document.getElementById(link.hash.slice(1)));
function trackSection() {
  const active = headings.findLastIndex(heading => heading.getBoundingClientRect().top <= 90);
  links.forEach((link, i) => {
    if (i === active) link.setAttribute('aria-current', 'location');
    else link.removeAttribute('aria-current');
  });
}
addEventListener('scroll', trackSection, { passive:true });
trackSection();

const search = document.querySelector('#search');
const dialog = document.querySelector('dialog');
const input = dialog.querySelector('input');
const results = dialog.querySelector('nav');
let sections;
function filter() {
  const query = input.value.trim().toLowerCase();
  results.replaceChildren();
  const found = sections.filter(item => query ? item.text.toLowerCase().includes(query) : item.heading === item.title);
  found.sort((a,b) => Number(b.heading.toLowerCase().includes(query)) - Number(a.heading.toLowerCase().includes(query)));
  for (const item of found) {
    const link = document.createElement('a');
    link.href = item.href;
    link.textContent = item.heading;
    if (item.title !== item.heading) {
      const chapter = document.createElement('small');
      chapter.textContent = item.title;
      link.append(chapter);
    }
    results.append(link);
  }
  if (!found.length) results.textContent = 'No matching sections';
}
search.hidden = false;
search.onclick = async () => {
  toggle?.setAttribute('aria-expanded', 'false');
  dialog.showModal();
  input.select();
  try {
    sections ??= await fetch('/search.json').then(response => response.json());
    filter();
  } catch {
    results.textContent = 'Could not load the search index';
  }
};
input.oninput = () => { if (sections) filter(); };
input.onkeydown = event => {
  if (event.key === 'Enter') results.firstElementChild?.click();
  if (event.key === 'ArrowDown') {
    event.preventDefault();
    results.firstElementChild?.focus();
  }
};
results.onclick = () => dialog.close();
dialog.querySelector('button').onclick = () => dialog.close();
document.addEventListener('keydown', event => {
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
    event.preventDefault();
    search.click();
  }
});

for (const block of document.querySelectorAll('pre')) {
  const copy = document.createElement('button');
  copy.textContent = 'Copy';
  copy.className = 'copy';
  block.before(copy);
  copy.onclick = async () => {
    try {
      await navigator.clipboard.writeText(block.textContent);
      copy.textContent = 'Copied';
    } catch {
      window.getSelection().selectAllChildren(block);
      copy.textContent = 'Press ⌘C';
    }
    setTimeout(() => copy.textContent = 'Copy', 1800);
  };
}
for (const link of document.querySelectorAll('.zoom')) {
  link.onclick = event => {
    if (event.metaKey || event.ctrlKey || event.shiftKey) return;
    event.preventDefault();
    const view = document.createElement('dialog');
    view.className = 'large';
    view.setAttribute('aria-label', 'Enlarged image');
    const close = document.createElement('button');
    close.textContent = 'Close';
    view.append(link.firstElementChild.cloneNode(), close);
    view.onclick = () => view.close();
    view.onclose = () => view.remove();
    document.body.append(view);
    view.showModal();
  };
}
