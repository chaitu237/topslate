// The preview page's behaviour: asks the program for one frame at a time as raw pixels, draws it on
// a canvas, and keeps time. All the text it shows comes in through `cfg`. In measure mode it plays
// from the start for `cfg.seconds` and sends back what it saw.
(function (cfg) {
  // A page started before this one (another project, an earlier visit) is stopped first: its sound and
  // its timers must not outlive its screen.
  if (window.__stopPage) { window.__stopPage(); }
  const canvas = document.getElementById('screen');
  const ctx = canvas.getContext('2d');
  const play = document.getElementById('play');
  const scrub = document.getElementById('scrub');
  const stats = document.getElementById('stats');
  const playhead = document.getElementById('playhead');
  const timeline = document.getElementById('tl-body');
  const scroller = document.getElementById('tl-scroll');
  const ruler = document.getElementById('tl-ruler');
  const rowEls = timeline ? Array.from(timeline.querySelectorAll('.tl-row')) : [];
  const starts = cfg.starts || [];
  const frameMs = 1000 / cfg.fps;
  // In measure mode the page says what it is doing, so a stall is seen, not guessed at.
  const say = function (m) { if (cfg.measure) dioxus.send({ log: m }); };
  scrub.max = cfg.frames - 1;
  say('start ' + document.visibilityState);
  if (cfg.measure) setInterval(function () { say('tick ' + document.visibilityState + ' playing=' + playing + ' shown=' + shown + ' due=' + due + ' audio=' + (audio ? audio.currentTime.toFixed(2) + (audio.paused ? ' paused' : ' running') + ' ended=' + audio.ended : 'none') + ' wall=' + (performance.now() - audioWall).toFixed(0)); }, 1000);
  let playing = false, startAt = 0, startFrame = 0, current = -1, drawn = -1;
  let inflight = 0, shown = 0, late = 0, due = 0, slowest = 0;
  // Sound: the program's own mix, played by a plain audio element (the web view lets it start
  // without a click here; a WebAudio context stays suspended until one). While it plays it is the
  // clock the picture follows; if it cannot play the picture keeps time by the page's own clock and
  // says so.
  let audio = null, audioState = 'none', audioFrom = 0, audioWall = 0;
  let worstGap = 0, firstSound = null, drift = null, mark = null;
  async function loadSound() {
    try {
      const reply = await fetch('/mix.wav?v=' + cfg.version);
      audio = new Audio(URL.createObjectURL(await reply.blob()));
      audio.preload = 'auto';
      await new Promise(function (ok, no) {
        audio.addEventListener('canplaythrough', ok, { once: true });
        audio.addEventListener('error', function () { no(new Error('the sound would not load')); }, { once: true });
        audio.load();
      });
      if (audioState === 'none') audioState = 'ready';
    } catch (e) { audioState = 'failed: ' + e; }
  }
  // Started once, at the top: playback waits for it, so the sound is never half-loaded when it starts.
  let loading = null;
  async function startSound(fromSeconds) {
    stopSound();
    await loading;
    if (!audio) return;
    audio.currentTime = fromSeconds;
    try {
      await audio.play();
      audioState = 'playing';
      audioFrom = fromSeconds;
      audioWall = performance.now();
    } catch (e) { audioState = 'blocked: ' + e.name; }
  }
  function stopSound() { if (audio && !audio.paused) audio.pause(); }
  function soundRunning() { return audio && audioState === 'playing' && !audio.paused; }
  // Seconds into the video: by the sound while it plays, else by the page's clock.
  function clock() {
    if (soundRunning()) return audio.currentTime;
    return startFrame / cfg.fps + (performance.now() - startAt) / 1000;
  }

  async function draw(k) {
    const began = performance.now();
    const reply = await fetch('/frame/' + k + '?v=' + cfg.version);
    const bytes = await reply.arrayBuffer();
    const w = +reply.headers.get('x-width'), h = +reply.headers.get('x-height');
    // A later frame may already be on screen: an older answer is dropped, not drawn.
    if (k >= drawn || !playing) {
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
      ctx.putImageData(new ImageData(new Uint8ClampedArray(bytes), w, h), 0, 0);
      drawn = k;
    }
    return performance.now() - began;
  }
  // The playhead follows the picture, and the screen is told when it crosses into another scene.
  let lastScene = -1;
  function moved(k) {
    if (playhead && timeline) {
      const px = cfg.frames > 0 ? Math.min(1, k / cfg.frames) * timeline.clientWidth : 0;
      playhead.style.transform = 'translateX(' + px + 'px)';
      // Zoomed in, the view follows the playhead when it leaves what is shown.
      if (scroller && zoom > 1) {
        const view = scroller.clientWidth;
        if (px < scroller.scrollLeft || px > scroller.scrollLeft + view) scroller.scrollLeft = Math.max(0, px - view * 0.2);
      }
    }
    if (cfg.measure || starts.length === 0) return;
    let scene = 0;
    for (let i = 0; i < starts.length; i++) { if (starts[i] <= k) scene = i; }
    if (scene !== lastScene) { lastScene = scene; dioxus.send({ scene: scene }); drawSoon(); }
  }
  // The timeline, drawn from cfg.rows: only the blocks in view (and half a screen either side), so
  // drawing costs the same however long the video is. Zoom widens the body; the scroller shows part.
  let zoom = 1;
  const MIN_ZOOM = 1, MAX_ZOOM = 64;
  function seconds(ms) { const s = Math.floor(ms / 1000); return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0'); }
  // A block narrower than this is painted only; a wider one is also a labelled element (a button for
  // a scene), so a screen reader and a click reach it. Painting all of them is one quick pass.
  const LABELLED = 48;
  const paints = {};
  // Each kind's colours as the theme resolves them, read once from a hidden sample.
  function paintOf(kind) {
    if (paints[kind]) return paints[kind];
    const probe = document.createElement('div');
    probe.className = 'tl-clip ' + kind;
    probe.style.visibility = 'hidden';
    (rowEls[0] || document.body).appendChild(probe);
    const cs = getComputedStyle(probe);
    paints[kind] = { fill: cs.backgroundColor, line: cs.borderTopColor };
    probe.remove();
    return paints[kind];
  }
  const canvases = rowEls.map(function (el) {
    const c = document.createElement('canvas');
    c.className = 'tl-paint';
    c.setAttribute('aria-hidden', 'true');
    el.appendChild(c);
    return c;
  });
  function drawTimeline() {
    if (!timeline || !scroller || !cfg.rows) return;
    const W = timeline.clientWidth;
    if (W <= 0) return;
    const view = scroller.clientWidth;
    const x0 = scroller.scrollLeft;
    const from = x0 - view / 2, to = x0 + view * 1.5;
    const dpr = window.devicePixelRatio || 1;
    cfg.rows.forEach(function (row, r) {
      const el = rowEls[r], canvas = canvases[r];
      if (!el || !canvas) return;
      const h = el.clientHeight;
      // The paint covers what is shown, and moves with the view.
      if (canvas.width !== Math.round(view * dpr) || canvas.height !== Math.round(h * dpr)) {
        canvas.width = Math.round(view * dpr);
        canvas.height = Math.round(h * dpr);
        canvas.style.width = view + 'px';
        canvas.style.height = h + 'px';
      }
      canvas.style.left = x0 + 'px';
      const g = canvas.getContext('2d');
      g.setTransform(dpr, 0, 0, dpr, 0, 0);
      g.clearRect(0, 0, view, h);
      const paint = paintOf(row.kind);
      const labelled = [];
      for (const c of row.clips) {
        const left = c.left / 100 * W, width = c.width / 100 * W;
        if (left + width < from || left > to) continue;
        if (width >= LABELLED) { labelled.push([c, left, width]); continue; }
        if (left + width < x0 || left > x0 + view) continue;
        g.fillStyle = paint.fill;
        g.fillRect(left - x0, 5, Math.max(width - 1, 1), h - 10);
        if (c.scene === lastScene && c.scene !== null && c.scene !== undefined) {
          g.strokeStyle = paint.line;
          g.lineWidth = 2;
          g.strokeRect(left - x0 + 1, 6, Math.max(width - 2, 1), h - 12);
        }
      }
      const made = [canvas];
      for (const [c, left, width] of labelled) {
        let b;
        if (c.scene !== null && c.scene !== undefined) {
          b = document.createElement('button');
          b.type = 'button';
          b.className = 'tl-clip scene' + (c.scene === lastScene ? ' on' : '');
          b.addEventListener('click', function () { window.__seek && window.__seek(c.start); });
        } else {
          b = document.createElement('div');
          b.className = 'tl-clip ' + row.kind;
          b.title = c.label;
        }
        b.style.left = left + 'px';
        b.style.width = width + 'px';
        b.textContent = c.label;
        made.push(b);
      }
      el.replaceChildren.apply(el, made);
    });
    if (ruler && cfg.total_ms > 0) {
      // Marks at least 70 pixels apart, at a round number of seconds.
      const perMs = W / cfg.total_ms;
      const step = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1200].map(function (x) { return x * 1000; })
        .find(function (x) { return x * perMs >= 70; }) || 1200000;
      const ticks = [];
      for (let ms = Math.max(0, Math.floor(from / perMs / step) * step); ms <= cfg.total_ms && ms * perMs <= to; ms += step) {
        const t = document.createElement('span');
        t.className = 'tick';
        t.style.left = (ms * perMs) + 'px';
        t.textContent = seconds(ms);
        ticks.push(t);
      }
      ruler.replaceChildren.apply(ruler, ticks);
    }
    if (playhead) playhead.style.transform = 'translateX(' + (cfg.frames > 0 ? Math.min(1, Math.max(current, 0) / cfg.frames) * W : 0) + 'px)';
  }
  let drawPending = false;
  function drawSoon() {
    if (drawPending) return;
    drawPending = true;
    requestAnimationFrame(function () { drawPending = false; drawTimeline(); });
  }
  // Zoom keeps the playhead where it is on screen.
  function zoomTo(z) {
    if (!timeline || !scroller) return;
    const before = timeline.clientWidth;
    const at = (Math.max(current, 0) / Math.max(cfg.frames, 1)) * before - scroller.scrollLeft;
    zoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));
    timeline.style.width = zoom > 1 ? (zoom * 100) + '%' : '';
    const after = timeline.clientWidth;
    scroller.scrollLeft = (Math.max(current, 0) / Math.max(cfg.frames, 1)) * after - at;
    drawTimeline();
  }
  if (scroller) scroller.addEventListener('scroll', drawSoon);
  const zoomIn = document.getElementById('zoom-in'), zoomOut = document.getElementById('zoom-out');
  if (zoomIn) zoomIn.addEventListener('click', function () { zoomTo(zoom * 2); });
  if (zoomOut) zoomOut.addEventListener('click', function () { zoomTo(zoom / 2); });
  function label() {
    play.textContent = playing ? cfg.pause : cfg.play;
    play.setAttribute('aria-pressed', String(playing));
  }
  function report() {
    // The counts are shown only while measuring; a person's Studio has no such line.
    if (!stats) return;
    stats.textContent = cfg.stats
      .replace('{shown}', shown).replace('{due}', due)
      .replace('{late}', late).replace('{slowest}', slowest.toFixed(0));
  }
  function stop() {
    // How far the sound's clock drifted from the page's own over the whole run, before it stops.
    if (soundRunning() && mark) {
      drift = (audio.currentTime - mark.sound) * 1000 - (performance.now() - mark.wall);
    }
    playing = false; stopSound(); label(); report();
  }
  function tick() {
    if (!playing) return;
    // The sound's rate is read between two moments, not from its start: it begins a little after
    // play() answers, and that start is not drift.
    if (soundRunning() && !mark && audio.currentTime > audioFrom + 1) mark = { sound: audio.currentTime, wall: performance.now() };
    const want = Math.floor(clock() * cfg.fps);
    if (want >= cfg.frames) { stop(); return; }
    due = want - startFrame + 1;
    if (soundRunning()) worstGap = Math.max(worstGap, Math.abs(current - want));
    if (want > current && inflight < 3) {
      current = want;
      scrub.value = want;
      moved(want);
      inflight++;
      draw(want).then(function (took) {
        inflight--;
        shown++;
        slowest = Math.max(slowest, took);
        // Late is measured against the clock the picture follows: how far behind that clock the
        // frame was when it reached the screen.
        if ((clock() - want / cfg.fps) * 1000 > 41) late++;
      });
    }
    next();
  }
  // A visible page is paced by the screen; a hidden one (WebKit stops animation callbacks there)
  // by a short timer, so playback and the measurement never depend on being seen.
  function next() {
    if (document.visibilityState === 'visible') requestAnimationFrame(tick);
    else setTimeout(tick, 8);
  }
  function toggle() {
    if (playing) { stop(); return; }
    playing = true;
    startFrame = current >= 0 && current < cfg.frames - 1 ? current : 0;
    drawn = -1;
    label();
    const began = performance.now();
    startSound(startFrame / cfg.fps).then(function () {
      // The picture and the sound start together: the clock starts when the sound does.
      startAt = performance.now();
      if (soundRunning() && firstSound === null) firstSound = startAt - began;
      next();
    });
  }
  // A fingerprint of what is on the canvas, to compare with the program's own frame.
  function fingerprint() {
    const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
    let h = 0x811c9dc5;
    for (let i = 0; i < data.length; i++) { h ^= data[i]; h = Math.imul(h, 0x01000193) >>> 0; }
    return h >>> 0;
  }
  async function seek(k) {
    current = k;
    drawn = -1;
    moved(k);
    await draw(k);
  }
  play.addEventListener('click', toggle);
  scrub.addEventListener('input', function () {
    if (playing) stop();
    seek(+scrub.value);
  });
  const reporter = setInterval(report, 250);
  // A click on the timeline moves the playhead there (a click on a scene's own block selects it).
  if (timeline) {
    timeline.addEventListener('click', function (e) {
      if (e.target.closest('button')) return;
      const box = timeline.getBoundingClientRect();
      const k = Math.max(0, Math.min(cfg.frames - 1, Math.floor((e.clientX - box.left) / box.width * cfg.frames)));
      if (playing) stop();
      scrub.value = k;
      seek(k);
    });
  }
  // The playhead is placed in pixels (moving it then costs no layout), so it is placed again when the
  // window changes size.
  function replace() { moved(current < 0 ? 0 : current); drawTimeline(); }
  window.addEventListener('resize', replace);
  window.__seek = function (k) { if (playing) stop(); scrub.value = k; return seek(k); };
  window.__stopPage = function () {
    if (playing) stop(); else stopSound();
    clearInterval(reporter);
    window.removeEventListener('resize', replace);
    window.removeEventListener('keydown', onKey);
    window.__frame = null;
    window.__seek = null;
    window.__stopPage = null;
  };
  label();
  loading = loadSound();
  loading.then(function () { say('sound ' + audioState); });
  // The timeline measurement (E16a): frame times while the playhead moves, then while the timeline
  // zooms and scrolls, from the web view's own frame clock.
  async function frameTimes(ms, step) {
    const gaps = [];
    await new Promise(function (done) {
      let last = performance.now(), i = 0;
      const end = last + ms;
      function frame(now) {
        gaps.push(now - last);
        last = now;
        step(i++);
        if (now < end) requestAnimationFrame(frame); else done();
      }
      requestAnimationFrame(frame);
    });
    gaps.shift();
    gaps.sort(function (a, b) { return a - b; });
    return {
      frames: gaps.length,
      p95_ms: gaps.length ? gaps[Math.floor(gaps.length * 0.95)] : 0,
      worst_ms: gaps.length ? gaps[gaps.length - 1] : 0,
      missed: gaps.filter(function (g) { return g > 25; }).length,
    };
  }
  async function measureTimeline() {
    const clips = (cfg.rows || []).reduce(function (n, r) { return n + r.clips.length; }, 0);
    const idle = await frameTimes(2000, function () {});
    // The playhead moves one picture a screen frame, with the scene messages playback sends.
    const moving = await frameTimes(3000, function (i) {
      const k = i % cfg.frames;
      scrub.value = k;
      moved(k);
    });
    // Zoomed from 1x to 8x and scrolled across, as a person would look along a long video.
    const zoomed = await frameTimes(3000, function (i) {
      zoom = 1 + 7 * ((i % 180) / 180);
      timeline.style.width = zoom > 1 ? (zoom * 100) + '%' : '';
      scroller.scrollLeft = Math.max(0, scroller.scrollWidth - scroller.clientWidth) * ((i % 90) / 90);
      drawTimeline();
    });
    zoomTo(1);
    return { clips: clips, idle: idle, playhead: moving, zoom: zoomed };
  }
  // The playhead's frame, asked for by an edit (split at the playhead).
  window.__frame = function () { return current < 0 ? 0 : current; };
  // Keys for the edits, on a project of the person's own; not while typing in a field.
  function onKey(e) {
    const t = e.target;
    if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)) return;
    if (!e.metaKey && !e.ctrlKey && !e.altKey && (e.key === '=' || e.key === '+')) { e.preventDefault(); zoomTo(zoom * 2); return; }
    if (!e.metaKey && !e.ctrlKey && !e.altKey && e.key === '-') { e.preventDefault(); zoomTo(zoom / 2); return; }
    if (!cfg.edit_keys) return;
    let word = null;
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'z') word = e.shiftKey ? 'redo' : 'undo';
    else if (e.metaKey || e.ctrlKey || e.altKey) return;
    else if (e.key === 's' || e.key === 'S') word = 'split';
    else if (e.key === '[') word = 'shorter';
    else if (e.key === ']') word = 'longer';
    else if (e.key === 'Delete' || e.key === 'Backspace') word = 'delete';
    else if (e.key === ' ') { e.preventDefault(); toggle(); return; }
    if (word) { e.preventDefault(); dioxus.send({ key: word }); }
  }
  window.addEventListener('keydown', onKey);
  drawTimeline();
  seek(cfg.start_at || 0).then(function () {
    say('first frame drawn');
    if (cfg.timeline_measure) {
      measureTimeline().then(function (found) { dioxus.send({ timeline: found }); });
      return;
    }
    if (!cfg.measure) return;
    toggle();
    setTimeout(async function () {
      stop();
      const result = { shown: shown, due: due, late: late, slowest_ms: slowest, seconds: cfg.seconds, sound: audioState, sound_started_ms: firstSound, worst_gap_frames: worstGap, sound_drift_ms: drift };
      // Then the picture itself: frames at the start, the middle and near the end, as drawn.
      result.canvas = {};
      for (const k of cfg.check) {
        await seek(k);
        result.canvas[k] = fingerprint();
      }
      dioxus.send(result);
    }, cfg.seconds * 1000 + 300);
  });
})
