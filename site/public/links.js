const library = document.querySelector('.library');
const rows = [...library.querySelectorAll('.link-row')];
const filters = library.querySelector('.collections');
const count = library.querySelector('.link-count');
let selected = rows[0];

function read(row) {
  selected = row;
  for (const button of rows) {
    button.setAttribute('aria-pressed', button === row);
    document.getElementById(button.getAttribute('aria-controls')).hidden = button !== row;
  }
}

for (const row of rows) {
  row.disabled = false;
  row.onclick = () => read(row);
}
for (const filter of filters.children) {
  filter.onclick = () => {
    for (const button of filters.children) button.setAttribute('aria-pressed', button === filter);
    const {collection} = filter.dataset;
    for (const {parentElement: item} of rows) {
      item.hidden = Boolean(collection) && item.dataset.collection !== collection;
    }
    const visible = rows.filter(row => !row.parentElement.hidden);
    count.textContent = visible.length === 1 ? '1 link' : visible.length + ' links';
    if (!visible.includes(selected)) read(visible[0]);
  };
}
filters.hidden = false;
