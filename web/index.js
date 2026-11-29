// @ts-check
const localTime = new Intl.DateTimeFormat(undefined, {
  year: 'numeric', month: '2-digit', day: '2-digit',
  hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
});
for (const element of document.querySelectorAll('time[datetime]')) {
  if (!(element instanceof HTMLTimeElement)) continue;
  const instant = new Date(element.dateTime);
  if (Number.isNaN(instant.getTime())) continue;
  element.textContent = localTime.format(instant);
  element.title = localTime.resolvedOptions().timeZone;
}

const list = document.querySelector('#entries');
const buttons = [...document.querySelectorAll('button[data-sort]')];
if (list instanceof HTMLTableSectionElement) {
  const rows = [...list.querySelectorAll('tr')].filter(row => row.hasAttribute('data-name'));
  let key = 'name';
  let ascending = true;
  /** @param {string} a @param {string} b */
  const compare = (a, b) => a < b ? -1 : a > b ? 1 : 0;
  /** @param {string} a @param {string} b */
  const compareInstants = (a, b) => {
    const left = BigInt(a);
    const right = BigInt(b);
    return left < right ? -1 : left > right ? 1 : 0;
  };
  const update = () => {
    rows.sort((a, b) => {
      const folder = Number(b.dataset.directory === 'true') - Number(a.dataset.directory === 'true');
      if (folder) return folder;
      const nameA = a.dataset.name ?? '';
      const nameB = b.dataset.name ?? '';
      const order = key === 'name'
        ? compare((a.dataset[key] ?? '').toLowerCase(), (b.dataset[key] ?? '').toLowerCase())
        : key === 'modified'
          ? compareInstants(a.dataset.modified ?? '0', b.dataset.modified ?? '0')
          : Number(a.dataset.size) - Number(b.dataset.size);
      return (ascending ? 1 : -1) * (order || compare(nameA, nameB));
    });
    for (const row of rows) list.append(row);
    for (const button of buttons) {
      if (!(button instanceof HTMLButtonElement)) continue;
      const active = button.dataset.sort === key;
      button.closest('th')?.setAttribute('aria-sort', active ? (ascending ? 'ascending' : 'descending') : 'none');
      for (const [selector, visible] of [['.sort-up', active && ascending], ['.sort-down', active && !ascending], ['.sort-neutral', !active]]) {
        const icon = button.querySelector(String(selector));
        if (icon instanceof HTMLElement) icon.hidden = !visible;
      }
    }
  };
  for (const button of buttons) {
    if (!(button instanceof HTMLButtonElement)) continue;
    button.disabled = false;
    button.addEventListener('click', () => {
      const selected = button.dataset.sort ?? 'name';
      ascending = selected === key ? !ascending : true;
      key = selected;
      update();
    });
  }
}
