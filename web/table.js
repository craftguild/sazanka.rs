// @ts-check
(() => {
  const entries = document.getElementById('entries');
  const actions = document.getElementById('actions');
  const panel = document.getElementById('preview-actions');
  const header = document.querySelector('#file-list thead tr');
  const actionHeader = panel?.querySelector('thead tr');
  if (!(entries instanceof HTMLTableSectionElement) || !(actions instanceof HTMLTableSectionElement)
      || !(panel instanceof HTMLElement) || !(header instanceof HTMLTableRowElement)
      || !(actionHeader instanceof HTMLTableRowElement)) return;
  const list = entries;
  const targets = actions;
  const leftHeader = header;

  /** @param {HTMLTableRowElement} row */
  const counterpart = row => document.getElementById(row.hasAttribute('data-parent') ? 'preview-action-parent' : `preview-action-${row.dataset.entryId}`);
  function synchronize() {
    const pairs = [...list.rows].map(left => ({ left, right: counterpart(left) }));
    if (pairs.some((pair, i) => targets.rows[i] !== pair.right)) {
      for (const { right } of pairs) if (right) targets.append(right);
    }
    const sizes = [{ right: actionHeader, height: leftHeader.getBoundingClientRect().height },
      ...pairs.map(({ left, right }) => ({ right, height: left.getBoundingClientRect().height }))];
    for (const { right, height } of sizes) {
      if (right instanceof HTMLElement && right.style.height !== `${height}px`) right.style.height = `${height}px`;
    }
  }
  panel.hidden = false;
  synchronize();
  const sizes = new ResizeObserver(synchronize);
  sizes.observe(header);
  for (const row of entries.rows) sizes.observe(row);
  const order = new MutationObserver(synchronize);
  order.observe(entries, { childList: true });
  window.addEventListener('pageshow', synchronize);
})();
