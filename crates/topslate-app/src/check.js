// The audit run by `topslate-app --check-screens`: goes to each screen and lists what a keyboard or
// a screen reader would meet, so a control with no name, a missing landmark or a page with no
// heading is found by a test, not by a person.
(function (cfg) {
  const wait = function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };
  function nameOf(el) {
    const label = el.getAttribute('aria-label');
    if (label && label.trim()) return label.trim();
    if (el.tagName === 'IMG') { const alt = (el.getAttribute('alt') || '').trim(); if (alt) return alt; }
    if (el.labels && el.labels.length) return el.labels[0].textContent.trim();
    const text = (el.textContent || '').trim();
    if (text) return text;
    return (el.getAttribute('title') || '').trim();
  }
  function audit() {
    const all = Array.from(document.querySelectorAll('button, input, select, textarea, a[href], [tabindex]'));
    const interactive = all.filter(function (el) { return !el.disabled && el.tabIndex >= 0 && el.getClientRects().length > 0; });
    const unnamed = interactive.filter(function (el) { return !nameOf(el); }).map(function (el) { return el.outerHTML.slice(0, 80); });
    // A picture hidden from screen readers (aria-hidden: decoration, such as the timeline's painted
    // blocks, whose scenes are the labelled list beside it) is never met by one, so it needs no name.
    const images = Array.from(document.querySelectorAll('canvas, img')).filter(function (el) { return !el.closest('[aria-hidden="true"]') && !nameOf(el); }).map(function (el) { return el.outerHTML.slice(0, 80); });
    return {
      interactive: interactive.length,
      names: interactive.map(nameOf),
      unnamed: unnamed.concat(images),
      h1: document.querySelectorAll('h1').length,
      main: document.querySelectorAll('main').length,
      nav: document.querySelectorAll('nav[aria-label]').length,
      focus_style: getComputedStyle(document.documentElement).getPropertyValue('--focus').trim() !== '',
      icons: document.querySelectorAll('svg[data-icon]').length,
      icons_missing: Array.from(document.querySelectorAll('svg[data-icon]')).filter(function (s) { var p = s.querySelector('path'); return !p || !p.getAttribute('d'); }).map(function (s) { return s.getAttribute('data-icon'); }),
      header: document.querySelectorAll('header').length,
    };
  }
  async function palette() {
    const found = {};
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', metaKey: true, bubbles: true, cancelable: true }));
    await wait(600);
    const dialog = document.querySelector('[role=dialog]');
    found.open = !!dialog;
    found.label = dialog ? dialog.getAttribute('aria-label') : null;
    const input = document.getElementById('palette-input');
    found.focused = !!input && document.activeElement === input;
    const options = Array.from(document.querySelectorAll('[role=option]'));
    found.options = options.map(function (o) { return o.textContent.trim(); });
    found.first_selected = options.length > 0 && options[0].getAttribute('aria-selected') === 'true';
    if (input) {
      input.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
      await wait(400);
      found.moved = options.length < 2 || input.getAttribute('aria-activedescendant') === 'palette-opt-1';
      input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      await wait(400);
    }
    found.closed = !document.querySelector('[role=dialog]');
    return found;
  }
  async function run() {
    const out = {};
    // The welcome entry appears when the app has asked, in the background, whether it is needed.
    await wait(1500);
    for (const id of cfg.screens) {
      const button = document.getElementById('nav-' + id);
      if (!button) { out[id] = { missing_nav: true }; continue; }
      button.click();
      // The screen draws and its own checks come back: wait until the loading words are gone.
      const began = Date.now();
      await wait(600);
      const loading = [].concat(cfg.loading);
      while (loading.some(function (t) { return document.body.innerText.includes(t); }) && Date.now() - began < 20000) await wait(200);
      const found = audit();
      found.current = document.querySelector('nav [aria-current="page"]') ? document.querySelector('nav [aria-current="page"]').id : null;
      found.settled_ms = Date.now() - began;
      found.text = document.body.innerText.length;
      found.sample = document.body.innerText.slice(0, 160).replace(/\n+/g, ' | ');
      out[id] = found;
    }
    // Panels a screen opens (the Studio's Export): opened by their button, audited, and closed.
    for (const p of (cfg.panels || [])) {
      const nav = document.getElementById('nav-' + p.screen);
      if (!nav) { out[p.id] = { missing_nav: true }; continue; }
      nav.click();
      await wait(800);
      const opener = document.getElementById(p.open);
      if (!opener || opener.disabled) { out[p.id] = { missing_open: true }; continue; }
      opener.click();
      await wait(800);
      const found = audit();
      found.dialog = !!document.querySelector('[role=dialog]');
      const closer = document.getElementById(p.close);
      if (closer) closer.click();
      await wait(400);
      found.closed = !document.querySelector('[role=dialog]');
      out[p.id] = found;
    }
    const opened = await palette();
    dioxus.send({ screens: out, palette: opened });
  }
  run();
})
