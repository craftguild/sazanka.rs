// @ts-check
(() => {
  const container = document.getElementById('preview');
  const imageElement = container?.querySelector('.preview-image');
  const statusElement = container?.querySelector('.preview-status');
  const sheetElement = document.getElementById('preview-sheet');
  const titleElement = document.getElementById('preview-sheet-title');
  const contentElement = sheetElement?.querySelector('.preview-sheet-content');
  const closeElement = sheetElement?.querySelector('[data-preview-close]');
  if (!(container instanceof HTMLElement) || !(imageElement instanceof HTMLImageElement) || !(statusElement instanceof HTMLElement)
      || !(sheetElement instanceof HTMLDialogElement) || !(titleElement instanceof HTMLElement)
      || !(contentElement instanceof HTMLElement) || !(closeElement instanceof HTMLButtonElement)) return;
  const bubble = container;
  const picture = imageElement;
  const status = statusElement;
  const sheet = sheetElement;
  const sheetTitle = titleElement;
  const sheetContent = contentElement;
  /** @type {HTMLButtonElement | null} */
  let opener = null;

  /** @type {HTMLTableRowElement | null} */
  let active = null;
  /** @type {HTMLAnchorElement | null} */
  let link = null;
  /** @type {AbortController | null} */
  let controller = null;
  /** @type {string | null} */
  let objectUrl = null;
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let timer;
  let focusFrame = 0;
  let epoch = 0;
  let x = 0;
  let y = 0;
  let side = 'below';
  let source = 'pointer';
  let scrollX = 0;
  let scrollY = 0;
  /** @type {Map<Element, {left: number, top: number}>} */
  const scrollPositions = new Map();

  /** @param {HTMLTableRowElement} row */
  const buttonFor = row => document.getElementById(`preview-action-${row.dataset.entryId}`)?.querySelector('button');

  function dismiss() {
    epoch += 1;
    clearTimeout(timer);
    controller?.abort();
    controller = null;
    if (objectUrl) URL.revokeObjectURL(objectUrl);
    objectUrl = null;
    picture.removeAttribute('src');
    picture.onload = null;
    picture.onerror = null;
    if (active) buttonFor(active)?.removeAttribute('aria-describedby');
    active = null;
    link = null;
    scrollPositions.clear();
    bubble.hidden = true;
    const previous = opener;
    opener = null;
    if (sheet.open) sheet.close();
    document.documentElement.classList.remove('preview-sheet-open');
    document.body.append(bubble);
    bubble.setAttribute('role', 'tooltip');
    previous?.setAttribute('aria-expanded', 'false');
    previous?.focus({ preventScroll: true });
    // Restoring focus can queue another preview during the close operation.
    cancelAnimationFrame(focusFrame);
  }

  function position() {
    if (sheet.open) {
      picture.style.maxWidth = 'min(320px, 100%)';
      picture.style.maxHeight = 'min(320px, 50dvh)';
      return;
    }
    const margin = 12;
    const gap = 14;
    const available = side === 'below' ? window.innerHeight - y : y;
    picture.style.maxHeight = `${Math.max(1, available - gap - margin - 18)}px`;
    picture.style.maxWidth = `${Math.max(1, Math.min(320, window.innerWidth - margin * 2 - 18))}px`;
    const { width, height } = bubble.getBoundingClientRect();
    const left = Math.max(margin, Math.min(x - width / 2, window.innerWidth - width - margin));
    const top = side === 'below' ? y + gap : y - gap - height;
    bubble.style.left = `${left}px`;
    bubble.style.top = `${Math.max(margin, Math.min(top, window.innerHeight - height - margin))}px`;
    bubble.style.setProperty('--preview-arrow-x', `${Math.max(12, Math.min(x - left, width - 12))}px`);
    bubble.dataset.side = side;
  }

  /** @param {number} current */
  function unavailable(current) {
    if (current !== epoch) return;
    picture.hidden = true;
    status.hidden = false;
    status.textContent = 'Preview unavailable';
    bubble.dataset.state = 'unavailable';
    position();
  }

  async function load() {
    if (!active || !link) return;
    const current = epoch;
    const name = active.dataset.name ?? '';
    const url = new URL(link.href);
    if (url.origin !== window.location.origin) return;
    url.search = 'sazanka-preview=1';
    url.hash = '';
    controller = new AbortController();
    const signal = controller.signal;
    picture.hidden = true;
    status.hidden = false;
    const loadingLabel = document.createElement('span');
    loadingLabel.className = 'sr-only';
    loadingLabel.textContent = 'Loading preview…';
    status.replaceChildren(loadingLabel);
    bubble.dataset.state = 'loading';
    bubble.hidden = false;
    if (!sheet.open) buttonFor(active)?.setAttribute('aria-describedby', 'preview');
    position();
    try {
      const response = await fetch(url, { signal, cache: 'no-store', headers: { Accept: 'image/png' } });
      if (!response.ok || response.headers.get('content-type')?.split(';')[0] !== 'image/png') throw new Error('Preview unavailable');
      const blob = await response.blob();
      if (current !== epoch || signal.aborted) return;
      if (blob.size > 512 * 1024) throw new Error('Preview too large');
      objectUrl = URL.createObjectURL(blob);
      picture.onload = () => {
        if (current !== epoch) return;
        picture.hidden = false;
        status.hidden = true;
        bubble.dataset.state = 'ready';
        position();
      };
      picture.onerror = () => unavailable(current);
      picture.alt = `Preview of ${name}`;
      picture.src = objectUrl;
    } catch {
      if (!signal.aborted) unavailable(current);
    }
  }

  /** @param {HTMLTableRowElement} row @param {number} pointX @param {number} pointY @param {string} input */
  function activate(row, pointX, pointY, input) {
    if (sheet.open || active === row) return;
    dismiss();
    const anchor = row.querySelector('a.row-link');
    if (!(anchor instanceof HTMLAnchorElement)) return;
    active = row;
    link = anchor;
    source = input;
    x = pointX;
    y = pointY;
    side = window.innerHeight - y >= y ? 'below' : 'above';
    scrollX = window.scrollX;
    scrollY = window.scrollY;
    for (let parent = row.parentElement; parent; parent = parent.parentElement) {
      scrollPositions.set(parent, { left: parent.scrollLeft, top: parent.scrollTop });
    }
    timer = setTimeout(() => { void load(); }, 300);
  }

  /** @param {HTMLTableRowElement} row @param {HTMLButtonElement} button */
  function openSheet(row, button) {
    dismiss();
    const anchor = row.querySelector('a.row-link');
    if (!(anchor instanceof HTMLAnchorElement)) return;
    active = row;
    link = anchor;
    source = 'sheet';
    opener = button;
    button.setAttribute('aria-expanded', 'true');
    sheetTitle.textContent = row.dataset.name ?? 'Preview';
    sheetContent.append(bubble);
    bubble.removeAttribute('role');
    document.documentElement.classList.add('preview-sheet-open');
    sheet.showModal();
    void load();
  }

  for (const row of document.querySelectorAll('tr[data-preview="true"]')) {
    if (!(row instanceof HTMLTableRowElement)) continue;
    const cell = document.getElementById(`preview-action-${row.dataset.entryId}`)?.querySelector('td');
    const indicator = cell?.querySelector('.preview-indicator');
    if (!(cell instanceof HTMLTableCellElement) || !(indicator instanceof HTMLElement)) continue;
    const button = document.createElement('button');
    button.type = 'button';
    button.className = indicator.className;
    button.setAttribute('aria-label', `Preview ${row.dataset.name ?? 'file'}`);
    button.setAttribute('aria-haspopup', 'dialog');
    button.setAttribute('aria-controls', 'preview-sheet');
    button.setAttribute('aria-expanded', 'false');
    button.append(...indicator.childNodes);
    indicator.replaceWith(button);
    button.addEventListener('click', () => openSheet(row, button));
    cell.addEventListener('pointerenter', event => {
      if (event.pointerType !== 'touch' && matchMedia('(hover: hover) and (pointer: fine)').matches) activate(row, event.clientX, event.clientY, 'pointer');
    });
    cell.addEventListener('pointermove', event => {
      if (sheet.open || event.pointerType === 'touch' || !matchMedia('(hover: hover) and (pointer: fine)').matches) return;
      if (active !== row) activate(row, event.clientX, event.clientY, 'pointer');
      if (source !== 'pointer') return;
      x = event.clientX;
      y = event.clientY;
      if (!bubble.hidden) position();
    });
    cell.addEventListener('pointerleave', () => { if (active === row && source === 'pointer') dismiss(); });
    cell.addEventListener('focusin', () => {
      if (sheet.open || !button.matches(':focus-visible')) return;
      dismiss();
      // Choose the anchor after the browser's focus-induced scroll settles.
      focusFrame = requestAnimationFrame(() => {
        if (document.activeElement !== button || !button.matches(':focus-visible')) return;
        const rect = button.getBoundingClientRect();
        activate(row, rect.left + Math.min(rect.width / 2, 120), rect.top + rect.height / 2, 'focus');
      });
    });
    cell.addEventListener('focusout', () => { if (active === row && source !== 'sheet') dismiss(); });
  }
  closeElement.addEventListener('click', dismiss);
  sheet.addEventListener('cancel', event => { event.preventDefault(); dismiss(); });
  sheet.addEventListener('click', event => {
    const rect = sheet.getBoundingClientRect();
    if (event.target === sheet && (event.clientX < rect.left || event.clientX > rect.right || event.clientY < rect.top || event.clientY > rect.bottom)) dismiss();
  });
  window.addEventListener('scroll', event => {
    if (!active || sheet.open) return;
    // Ignore a queued notification for a scroll already captured by activation.
    if (event.target === document || event.target === window) {
      if (window.scrollX === scrollX && window.scrollY === scrollY) return;
    } else if (event.target instanceof Element) {
      const before = scrollPositions.get(event.target);
      if (before && before.left === event.target.scrollLeft && before.top === event.target.scrollTop) return;
    }
    dismiss();
  }, true);
  window.addEventListener('resize', () => { if (sheet.open) position(); else dismiss(); });
  window.addEventListener('pagehide', dismiss);
  document.addEventListener('pointerdown', () => { if (!sheet.open) dismiss(); });
  document.addEventListener('keydown', event => { if (event.key === 'Escape') dismiss(); });
  document.addEventListener('click', event => {
    if (event.target instanceof Element && event.target.closest('button[data-sort]')) dismiss();
  });
  document.addEventListener('visibilitychange', () => { if (document.hidden) dismiss(); });
})();
