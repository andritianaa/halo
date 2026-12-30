// The desktop at the top of the home page: a working model of Halo, for people without a PC at
// hand. Nothing typed or dropped here leaves the page.
(() => {
  const desk = document.querySelector('[data-desk]');
  if (!desk) return;
  const w = JSON.parse(document.getElementById('desk-words').textContent);
  const $ = (selector, root = desk) => root.querySelector(selector);
  const $$ = (selector, root = desk) => [...root.querySelectorAll(selector)];
  const icon = name => `<i class="i i-${name}"></i>`;
  const text = value => value.replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
  const make = (tag, name, html = '') => Object.assign(document.createElement(tag), { className: name, innerHTML: html });
  const clamp = (value, low, high) => Math.max(low, Math.min(high, value));
  const touch = matchMedia('(hover: none)').matches;
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const small = () => desk.clientWidth < 720;

  const state = {
    page: null, last: 'media', dock: 'top', island: false, accent: null, hover: true, hide: false, shown: true, autoStart: true,
    track: 0, at: 78, playing: true, focus: 18 * 60 + 42, length: 25 * 60, running: true, sessions: 2,
    tasks: [[w.task1, false], [w.task2, false], [w.task3, false]],
    shelf: [], colors: ['#1F9D6B', '#7FD8B0'],
    clips: [{ kind: 'type', text: w.clip1 }, { kind: 'type', text: w.clip2 }],
  };
  const tracks = [
    { title: w.song1, artist: w.artists[0], length: 214, tint: '#4fc98a', bands: ['#0b3b2a', '#12694a', '#1f9d6b', '#7fd8b0', '#fff'] },
    { title: w.song2, artist: w.artists[1], length: 187, tint: '#ff6f91', bands: ['#4a0d22', '#8f1a3f', '#d63a63', '#f7a1b8', '#fff'] },
    { title: w.song3, artist: w.artists[2], length: 241, tint: '#ff9b54', bands: ['#4a1d0a', '#97380e', '#e0611c', '#ffb27d', '#fff'] },
  ];
  const time = seconds => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, '0')}`;
  const cover = ({ bands }) => `<svg viewBox="0 0 100 100" aria-hidden="true"><rect width="100" height="100" fill="${bands[0]}"/>${bands.slice(1).map((c, i) => `<circle cx="100" cy="100" r="${[100, 76, 52, 28][i]}" fill="${c}"/>`).join('')}</svg>`;

  /* ---------- The notch ---------- */
  // Places a notch in a room, on the edge and in the size it has in the app.
  function fit(node, room, unit, kind, { dock, island }) {
    const [edge, end = 'middle'] = dock.split('-');
    const along = { left: 0, top: 0, middle: .5, right: 1, bottom: 1 }[end];
    const side = edge === 'left' || edge === 'right';
    const upright = side && kind === 'closed';
    const [w, h] = (upright ? [...SIZES[kind]].reverse() : SIZES[kind]).map(length => length * unit);
    const gap = island ? 8 * unit : 0, margin = 20 * unit;
    const place = (space, size) => Math.max(0, margin + (space - size - margin * 2) * along);
    const x = edge === 'left' ? gap : edge === 'right' ? room[0] - w - gap : place(room[0], w);
    const y = edge === 'top' ? gap : edge === 'bottom' ? room[1] - h - gap : place(room[1], h);
    Object.assign(node.dataset, { edge, kind: kind === 'drop' ? 'closed' : kind, upright, island });
    node.classList.toggle('gliding', kind === 'drop');
    node.style.setProperty('--u', `${unit}px`);
    Object.assign(node.style, { width: `${w}px`, height: `${h}px`, transform: `translate3d(${x}px, ${y}px, 0)` });
  }
  const TABS = [
    ['media', 'home', w.music], ['files', 'tray', w.shelf], ['halo', 'n-groupapp', 'Halo'],
    ['notes', 'n-notes', 'Halo notes'], ['capture', 'n-screenshot', w.captureArea], ['color', 'n-color', w.picker],
    ['clips', 'n-clipboardhistory', w.clipboard], ['vault', 'n-vault', w.vault],
  ];
  const SIZES = { closed: [230, 34], media: [480, 148], files: [480, 190], halo: [518, 328], toast: [290, 34], drop: [34, 34] };
  const months = w.months;
  const ticks = Array.from({ length: 60 }, (_, i) => `<path d="M0 -${i % 5 ? 41 : 41}V-${i % 5 ? 38 : 33}" transform="rotate(${i * 6})" class="${i % 5 ? '' : 'hour'}"/>`).join('');

  const notch = make('div', 'notch-live', `
    <button class="n-closed" type="button" aria-label="${w.openNotch}"><span class="n-cover"></span><span class="bars"><b></b><b></b><b></b><b></b><b></b></span></button>
    <div class="n-toast" role="status"></div>
    <div class="n-open">
      <div class="n-bar">
        <div>${TABS.map(([id, name, label]) => `<button type="button" data-tab="${id}" aria-label="${label}" title="${label}">${icon(name)}</button>`).join('')}</div>
        <div><span>${icon('bluetooth')}</span><span class="wide">${icon('battery')}</span><span>${icon('shelf')}</span><button type="button" data-open="monitors" aria-label="${w.monitors}" title="${w.monitors}">${icon('monitor')}</button><button type="button" data-open="appearance" aria-label="${w.settings}" title="${w.settings}">${icon('gear')}</button></div>
      </div>
      <section class="n-media" data-page="media">
        <div class="n-cover"></div>
        <div class="song"><strong></strong><span></span>
          <input type="range" min="0" max="100" value="0" aria-label="${w.seek}">
          <p><time></time><time></time></p>
          <div class="play"><button type="button" data-do="prev" aria-label="${w.previous}">${icon('prev')}</button><button type="button" data-do="play" aria-label="${w.playPause}">${icon('pause')}</button><button type="button" data-do="next" aria-label="${w.next}">${icon('next')}</button></div>
        </div>
        <span class="month"></span>
        <svg class="clock" viewBox="-44 -44 88 88" aria-hidden="true">${ticks}<text x="22" y="4.5"></text><path class="h" d="M0 0V-21"/><path class="m" d="M0 0V-33"/><path class="s" d="M0 8V-34"/><circle r="2"/></svg>
      </section>
      <section class="n-files" data-page="files"><div></div></section>
      <section class="n-halo" data-page="halo">
        <div class="tile gauges">
          ${['CPU', 'RAM'].map(name => `<div data-gauge="${name}"><svg viewBox="0 0 74 74" aria-hidden="true"><circle cx="37" cy="37" r="33"/><circle cx="37" cy="37" r="33" pathLength="100"/></svg><b></b><span>${name}</span></div>`).join('')}
          <p class="memory"></p><p>${icon('l-wifi')}${w.wifi}</p><p>${icon('l-battery')}82%</p>
        </div>
        <div class="tile day"><span>${w.focus}</span>
          <div class="focus"><b></b><button type="button" data-do="focus" aria-label="${w.startPause}">${icon('l-pause')}</button><button type="button" data-do="reset" aria-label="${w.reset}">${icon('l-rotate-ccw')}</button></div>
          <div class="line"><i></i></div><span class="sessions"></span><strong>${w.today}</strong><ul></ul>
        </div>
      </section>
    </div>`);
  $('.notch').replaceWith(notch);

  let toast = '', toastTimer, closeTimer, openTimer;
  function shape() {
    const width = desk.clientWidth;
    fit(notch, [width, desk.clientHeight], Math.min(1.2, (width - 20) / 520), state.page || (toast ? 'toast' : 'closed'), state);
    for (const page of $$('[data-page]', notch)) page.hidden = page.dataset.page !== (state.page || state.last);
    for (const tab of $$('[data-tab]', notch)) tab.classList.toggle('on', tab.dataset.tab === (state.page || state.last));
    $('.n-open', notch).inert = !state.page;
  }
  function open(page) { if (!state.shown) return; clearTimeout(closeTimer); state.page = state.last = page; draw(); }
  // It travels as a drop, then takes the shape of its new edge.
  let gliding;
  function glide(dock) {
    clearTimeout(gliding);
    state.page = null;
    const from = state.dock;
    state.dock = dock;
    if (still || from === dock) return shape();
    const drop = at => fit(notch, [desk.clientWidth, desk.clientHeight], Math.min(1.2, (desk.clientWidth - 20) / 520), 'drop', { ...state, dock: at });
    drop(from);
    gliding = setTimeout(() => { drop(dock); gliding = setTimeout(shape, 360); }, 160);
  }
  function close() { state.page = null; shape(); }
  function say(message, name = 'l-check') {
    toast = message;
    $('.n-toast', notch).innerHTML = icon(name) + `<span>${text(message)}</span>`;
    if (!state.shown) {
      $('.corner')?.remove();
      const corner = make('div', 'corner', $('.n-toast', notch).innerHTML);
      desk.append(corner);
      setTimeout(() => corner.remove(), 2600);
    }
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { toast = ''; shape(); }, 2600);
    if (state.page) close(); else shape();
  }
  // Like the app: resting on it opens it, leaving closes it.
  notch.addEventListener('pointerenter', event => {
    clearTimeout(closeTimer);
    if (event.pointerType === 'mouse' && state.hover && !state.page && !busy) openTimer = setTimeout(() => open(state.last), 130);
  });
  notch.addEventListener('pointerleave', event => {
    clearTimeout(openTimer);
    if (event.pointerType === 'mouse' && state.page) closeTimer = setTimeout(close, 650);
  });
  notch.addEventListener('wheel', event => {
    if (!state.page || !event.deltaY || state.page === 'halo') return;
    event.preventDefault();
    const page = event.deltaY > 0 ? 'files' : 'media';
    if (page !== state.page) open(page);
  }, { passive: false });
  notch.addEventListener('auxclick', event => { if (event.button === 1) { event.preventDefault(); act.play(); } });
  notch.addEventListener('mousedown', event => { if (event.button === 1) event.preventDefault(); });
  $('.n-closed', notch).addEventListener('click', () => { clearTimeout(openTimer); open(state.last); });

  function skip(step) { state.track = (state.track + step + tracks.length) % tracks.length; state.at = 0; state.playing = true; draw(); }
  const act = {
    prev: () => state.at > 4 ? (state.at = 0, draw()) : skip(-1), next: () => skip(1),
    play() { state.playing = !state.playing; draw(); },
    focus() { state.running = !state.running; draw(); },
    reset() { state.running = false; state.focus = state.length; draw(); },
  };
  desk.addEventListener('click', event => {
    const target = event.target.closest('button, [data-open]');
    if (!target) return;
    const { do: name, tab, open: page, task, remove, drop, copy, run } = target.dataset;
    if (name) act[name]?.();
    if (page) { close(); settings(page); }
    if (tab) {
      if (['media', 'files', 'halo'].includes(tab)) open(tab);
      else if (tab === 'notes') { close(); notes(); }
      else if (tab === 'capture') { close(); capture(); }
      else if (tab === 'color') { close(); pipette(); }
      else { close(); settings(tab); }
    }
    if (task) { state.tasks[task][1] = !state.tasks[task][1]; draw(); }
    if (remove) { state.tasks.splice(remove, 1); draw(); }
    if (drop) { state.shelf.splice(drop, 1); draw(); }
    if (copy) { put(copy); say(w.copied); }
    if (run) ({ capture, pipette, notes, search })[run]?.();
  });
  const put = value => { navigator.clipboard?.writeText(value).catch(() => {}); };

  const taskList = editing => state.tasks.map(([name, done], i) => `<li class="${done ? 'done' : ''}"><button type="button" data-task="${i}" aria-pressed="${done}"><i class="tick"></i>${text(name)}</button>${editing ? `<button type="button" class="round" data-remove="${i}" aria-label="${w.delete}">${icon('l-trash-2')}</button>` : ''}</li>`).join('');
  let seconds = 0;
  function draw() {
    const song = tracks[state.track];
    for (const place of $$('.n-cover', notch)) if (place.dataset.song !== song.title) { place.innerHTML = cover(song); place.dataset.song = song.title; }
    notch.style.setProperty('--tint', song.tint);
    notch.classList.toggle('playing', state.playing);
    $('.song strong').textContent = song.title;
    $('.song span').textContent = song.artist;
    $('.play [data-do=play]').innerHTML = icon(state.playing ? 'pause' : 'play');
    $('.n-files > div').innerHTML = state.shelf.length
      ? state.shelf.map((file, i) => `<div class="file">${icon(file.kind)}<span>${text(file.name)}</span><button type="button" data-drop="${i}" aria-label="${w.remove} ${text(file.name)}">${icon('l-x')}</button></div>`).join('')
      : `<p>${icon('tray')}${w.dropHere}</p>`;
    $('.n-halo ul').innerHTML = taskList(false);
    for (const place of $$('.sessions')) place.textContent = w.sessions.replace('{n}', state.sessions).replace('{min}', state.sessions * 25);
    for (const button of $$('[data-do=focus]')) button.innerHTML = icon(state.running ? 'l-pause' : 'l-play') + (button.closest('.win') ? (state.running ? w.pause : w.start) : '');
    for (const list of $$('.win .tasks')) list.innerHTML = taskList(true);
    for (const list of $$('.win .clips')) list.innerHTML = clipList();
    for (const list of $$('.win .colors')) list.innerHTML = colorList();
    tick(true);
    shape();
  }
  function tick(quiet) {
    const song = tracks[state.track], now = new Date();
    if (!quiet) {
      seconds++;
      if (state.playing && ++state.at > song.length) return skip(1);
      if (state.running && --state.focus <= 0) { state.running = false; state.sessions++; state.focus = state.length; draw(); say(w.breakTime, 'l-timer'); }
    }
    const [from, to] = $$('.song time');
    from.textContent = time(state.at); to.textContent = time(song.length);
    const range = $('.song input');
    if (document.activeElement !== range || !range.matches(':active')) range.value = state.at / song.length * 100;
    range.style.setProperty('--done', `${range.value}%`);
    const h = now.getHours(), m = now.getMinutes(), s = now.getSeconds();
    $('.clock .h').setAttribute('transform', `rotate(${h * 30 + m / 2})`);
    $('.clock .m').setAttribute('transform', `rotate(${m * 6 + s / 10})`);
    $('.clock .s').setAttribute('transform', `rotate(${s * 6})`);
    $('.clock text').textContent = now.getDate();
    $('.month').textContent = months[now.getMonth()];
    if (quiet !== true && seconds % 2 === 0 || !$('[data-gauge] b').textContent) {
      const levels = { CPU: Math.round(21 + Math.sin(seconds / 3) * 9 + Math.random() * 6), RAM: Math.round(61 + Math.sin(seconds / 11) * 2) };
      for (const [name, level] of Object.entries(levels)) {
        const place = $(`[data-gauge=${name}]`);
        $('b', place).textContent = `${level}%`;
        $('circle + circle', place).style.strokeDashoffset = 100 - level;
      }
      $('.memory').textContent = `${(levels.RAM * .16).toFixed(1).replace('.', w.comma)} / 16 ${w.gb}`;
    }
    for (const place of $$('.focus b, .win .timer')) place.textContent = time(state.focus).padStart(5, '0');
    for (const line of $$('.line i')) line.style.transform = `scaleX(${1 - state.focus / state.length})`;
  }
  $('.song input').addEventListener('input', event => { state.at = event.target.value / 100 * tracks[state.track].length; tick(true); });

  /* ---------- Desktop, windows ---------- */
  const files = [{ name: w.file1, kind: 'l-image' }, { name: w.file2, kind: 'l-file' }, { name: w.file3, kind: 'l-type' }];
  const icons = make('div', 'desk-files', files.map((f, i) => `<div class="desk-file" data-file="${i}">${icon(f.kind)}<span>${f.name}</span></div>`).join(''));
  const layer = make('div', 'wins');
  // With the notch off, Halo stays in the corner, as it does near the clock.
  const tray = make('button', 'tray', '<img src="/static/img/logo.svg" alt="">');
  tray.type = 'button';
  tray.dataset.open = 'appearance';
  tray.setAttribute('aria-label', w.settingsOf);
  desk.append(icons, layer, tray);

  icons.addEventListener('pointerdown', event => {
    const source = event.target.closest('.desk-file');
    if (!source) return;
    event.preventDefault();
    source.setPointerCapture(event.pointerId);
    const start = [event.clientX, event.clientY];
    const inside = e => { const r = notch.getBoundingClientRect(); return e.clientX > r.left - 40 && e.clientX < r.right + 40 && e.clientY > r.top - 30 && e.clientY < r.bottom + 40; };
    const move = e => {
      source.style.transform = `translate(${e.clientX - start[0]}px, ${e.clientY - start[1]}px)`;
      source.classList.add('dragged');
      const over = inside(e);
      notch.classList.toggle('over', over);
      if (over && state.page !== 'files') open('files');
    };
    const end = e => {
      source.removeEventListener('pointermove', move);
      source.classList.remove('dragged');
      source.style.transform = '';
      notch.classList.remove('over');
      if (e.type === 'pointerup' && inside(e)) { state.shelf.push(files[source.dataset.file]); state.shelf = state.shelf.slice(-4); open('files'); }
    };
    source.addEventListener('pointermove', move);
    source.addEventListener('pointerup', end, { once: true });
    source.addEventListener('pointercancel', end, { once: true });
  });
  // Real files too: only their names are read.
  desk.addEventListener('dragover', event => { if (event.dataTransfer?.types.includes('Files')) { event.preventDefault(); if (state.page !== 'files') open('files'); } });
  desk.addEventListener('drop', event => {
    event.preventDefault();
    for (const file of event.dataTransfer?.files || []) state.shelf.push({ name: file.name, kind: file.type.startsWith('image/') ? 'l-image' : 'l-file' });
    state.shelf = state.shelf.slice(-4);
    open('files');
  });

  const wins = new Map();
  let top = 1;
  function win(id, label, size, html) {
    let box = wins.get(id);
    if (!box) {
      box = make('div', `win win-${id}`, html);
      box.setAttribute('role', 'dialog');
      box.setAttribute('aria-label', label);
      box.addEventListener('pointerdown', () => { box.style.zIndex = ++top; });
      layer.append(box);
      wins.set(id, box);
      if (!small()) {
        const w = Math.min(size[0], desk.clientWidth - 48), h = Math.min(size[1], desk.clientHeight - 96);
        Object.assign(box.style, { width: `${w}px`, height: `${h}px`, left: `${desk.clientWidth - w - 40 - wins.size * 18}px`, top: `${(desk.clientHeight - h) / 2 + wins.size * 10}px` });
      }
      $('[data-close]', box).addEventListener('click', () => { box.remove(); wins.delete(id); });
      $('[data-grip]', box).addEventListener('pointerdown', event => {
        if (small() || event.target.closest('button, input')) return;
        const from = [event.clientX - box.offsetLeft, event.clientY - box.offsetTop];
        const move = e => { box.style.left = `${clamp(e.clientX - from[0], 60 - box.offsetWidth, desk.clientWidth - 60)}px`; box.style.top = `${clamp(e.clientY - from[1], 0, desk.clientHeight - 100)}px`; };
        addEventListener('pointermove', move);
        addEventListener('pointerup', () => removeEventListener('pointermove', move), { once: true });
      });
    }
    box.style.zIndex = ++top;
    return box;
  }

  /* ---------- Settings ---------- */
  const GROUPS = [
    [w.gNotch, 'n-groupnotch', [['appearance', w.appearance], ['behavior', w.behavior], ['tray', w.shelf]]],
    [w.gWork, 'n-groupwork', [['productivity', w.productivity], ['activity', w.activity]]],
    [w.gCapture, 'n-groupcapture', [['capture', w.capture], ['color', w.picker], ['images', w.images]]],
    [w.gText, 'n-grouptext', [['spotlight', 'Spotlight'], ['clips', w.clipboard], ['accent', 'Quick Accent']]],
    [w.gSecurity, 'n-groupsecurity', [['privacy', w.privacy], ['vault', w.vault]]],
    [w.gNetwork, 'n-groupnetwork', [['network', w.gNetwork]]],
    [w.gComputer, 'n-groupcomputer', [['monitors', w.systemMonitors], ['devices', w.devices]]],
    [w.gApp, 'n-groupapp', [['performance', w.performance], ['updates', w.updates]]],
  ];
  const PICTURES = { tray: 'n-trayAdvanced', activity: 'activity', images: 'images', spotlight: 'n-spotlight', accent: 'accent', privacy: 'n-privacy', vault: 'vault', devices: 'n-devices', performance: 'n-performance', updates: 'n-updates' };
  const COLORS = Object.fromEntries(['', '#8ab4f8', '#c0a6e8', '#e39ac4', '#e0b088', '#8fc7a4'].map((color, i) => [color, w.colors[i]]));
  const PLACES = ['top-left', 'top', 'top-right', 'bottom-left', 'bottom', 'bottom-right', 'left-top', 'left', 'left-bottom', 'right-top', 'right', 'right-bottom'];
  const clipList = () => state.clips.map(clip => `<li>${icon('l-' + clip.kind)}<span>${clip.color ? `<em data-color="${clip.color}"></em>` : ''}${text(clip.text)}</span><button type="button" class="round" data-copy="${text(clip.text)}" aria-label="${w.copy}">${icon('l-copy')}</button></li>`).join('');
  const colorList = () => state.colors.map(color => `<li><em data-color="${color}"></em><span>${color}</span><button type="button" class="round" data-copy="${color}" aria-label="${w.copy} ${color}">${icon('l-copy')}</button></li>`).join('');
  const toggle = (name, label, hint) => `<label class="row"><span>${label}<small>${hint}</small></span><input type="checkbox" role="switch" data-set="${name}" ${state[name] ? 'checked' : ''}></label>`;
  const PAGES = {
    appearance: () => `<div class="panel"><h4>${w.position}</h4><p>${w.positionHint}</p><div class="picker"><div>${PLACES.map(p => `<button type="button" data-dock="${p}" aria-label="${w.places[p]}" aria-pressed="${p === state.dock}"></button>`).join('')}</div></div></div>
      <div class="panel"><h4>${w.accentColor}</h4><div class="swatches">${Object.entries(COLORS).map(([c, n]) => `<button type="button" data-accent="${c}" data-color="${c || '#34c759'}" aria-label="${n}" aria-pressed="${(state.accent || '') === c}"></button>`).join('')}</div></div>
      <div class="panel">${toggle('island', w.island, w.islandHint)}</div>`,
    behavior: () => `<div class="panel">${toggle('shown', w.shown, w.shownHint)}${toggle('autoStart', w.autoStart, w.autoStartHint)}</div><div class="panel">${toggle('hover', w.hover, w.hoverHint)}${toggle('hide', w.hide, w.hideHint)}</div>`,
    productivity: () => `<div class="panel"><h4 class="soft">${w.focus}</h4><b class="timer"></b><div class="line"><i></i></div><div class="buttons"><button type="button" class="pill main" data-do="focus"></button><button type="button" class="pill" data-do="reset">${icon('l-rotate-ccw')}${w.reset}</button></div><p class="sessions"></p></div>
      <div class="panel"><h4>${w.today}</h4><form data-add><input type="text" placeholder="${w.newTask}…" aria-label="${w.newTask}" maxlength="60"><button class="pill">${icon('l-plus')}${w.add}</button></form><ul class="tasks">${taskList(true)}</ul></div>`,
    capture: () => `<div class="panel"><h4>${w.screenshot}</h4><p>${w.screenshotHint}</p><div class="buttons"><button type="button" class="pill main" data-run="capture">${icon('l-scan')}${w.selectArea}</button></div></div>`,
    color: () => `<div class="panel"><h4>${w.picker}</h4><p>${w.pickerHint}</p><div class="buttons"><button type="button" class="pill main" data-run="pipette">${icon('l-pipette')}${w.startPicker}</button></div></div><div class="panel"><h4>${w.history}</h4><ul class="colors">${colorList()}</ul></div>`,
    clips: () => `<div class="panel"><h4>${w.clipboard}</h4><p>${w.clipboardHint}</p><ul class="clips">${clipList()}</ul></div>`,
  };
  let settingsPage = 'appearance';
  function settings(page) {
    if (page === 'files') page = 'tray';
    settingsPage = page;
    const box = win('settings', w.settingsOf, [760, 580], `<aside><label>${icon('l-search')}<input type="search" placeholder="${w.searchField}" aria-label="${w.searchSettings}"></label><nav></nav></aside><div class="main"><header data-grip><h3></h3><button type="button" class="round" data-close aria-label="${w.close}">${icon('l-x')}</button></header><div class="page"></div></div>`);
    if (!box.dataset.ready) {
      box.dataset.ready = 1;
      $('input[type=search]', box).addEventListener('input', () => side(box));
      $('nav', box).addEventListener('click', event => { const id = event.target.closest('[data-page-id]')?.dataset.pageId; if (id) settings(id); });
      const page = $('.page', box);
      page.addEventListener('click', event => {
        const { dock, accent } = event.target.dataset;
        if (dock) { glide(dock); }
        if (accent !== undefined) { state.accent = accent || null; desk.style.setProperty('--on', accent || '#34c759'); }
        if (dock || accent !== undefined) for (const other of $$(dock ? '[data-dock]' : '[data-accent]', page)) other.setAttribute('aria-pressed', other === event.target);
      });
      page.addEventListener('change', event => { const name = event.target.dataset.set; if (name) { state[name] = event.target.checked; notch.classList.toggle('hides', state.hide); notch.classList.toggle('off', !state.shown); notch.inert = !state.shown; shape(); } });
      page.addEventListener('submit', event => { event.preventDefault(); const field = $('input', event.target); if (field.value.trim()) { state.tasks.push([field.value.trim(), false]); field.value = ''; draw(); } });
    }
    side(box);
    const label = GROUPS.flatMap(group => group[2]).find(([id]) => id === page)?.[1] || w.settings;
    $('h3', box).textContent = label;
    const body = $('.page', box);
    body.innerHTML = PAGES[page]?.() || (PICTURES[page]
      ? `<div class="picture"><img src="${w.shots}app-${PICTURES[page]}.webp?v=${w.v}" alt="${label}"></div>`
      : `<div class="panel"><h4>${label}</h4><p>${w.realPc} <a href="${page === 'network' ? w.networkDoc : w.computerDoc}">${w.realPcLink}</a></p></div>`);
    body.scrollTop = 0;
    paint(body);
    draw();
  }
  function side(box) {
    const plain = value => value.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
    const wanted = plain($('input[type=search]', box).value.trim());
    $('nav', box).innerHTML = GROUPS.map(([name, sign, pages]) => {
      const here = pages.some(([id]) => id === settingsPage);
      const shown = pages.filter(([, label]) => wanted ? plain(name + ' ' + label).includes(wanted) : here);
      if (wanted && !shown.length) return '';
      return `<button type="button" class="${here ? 'here' : ''}" data-page-id="${pages[0][0]}">${icon(sign)}${name}</button>` + shown.map(([id, label]) => `<button type="button" class="sub" data-page-id="${id}" ${id === settingsPage ? 'aria-current="page"' : ''}>${label}</button>`).join('');
    }).join('') || `<p>${w.noResult}</p>`;
  }
  // The page's security rules refuse style attributes; colours are set one by one.
  const paint = root => { for (const place of $$('[data-color]', root)) place.style.background = place.dataset.color; };
  new MutationObserver(() => paint(layer)).observe(layer, { childList: true, subtree: true });

  /* ---------- Halo notes ---------- */
  const docs = w.notes;
  let doc = 0;
  function notes() {
    const box = win('notes', 'Halo notes', [720, 520], `<aside><div data-side></div><button type="button" class="new">${icon('l-plus')}${w.newNote}</button></aside><div class="main"><header data-grip><span></span><button type="button" class="round" data-close aria-label="${w.close}">${icon('l-x')}</button></header><div class="paper" contenteditable="true" role="textbox" aria-multiline="true" aria-label="${w.noteText}" spellcheck="false"></div><div class="slash" hidden>${[['h1', w.heading], ['h2', w.subheading], ['todo', w.todo], ['ul', w.bullets]].map(([id, label]) => `<button type="button" data-block="${id}">${label}</button>`).join('')}</div></div>`);
    const paper = $('.paper', box), slash = $('.slash', box);
    const list = () => { $('[data-side]', box).innerHTML = docs.map(([name], i) => `<button type="button" data-doc="${i}" ${i === doc ? 'aria-current="true"' : ''}>${icon('l-file')}${text(name)}</button>`).join(''); $('header span', box).textContent = docs[doc][0]; };
    const show = () => { paper.innerHTML = docs[doc][1]; slash.hidden = true; list(); };
    if (!box.dataset.ready) {
      box.dataset.ready = 1;
      const block = () => { let node = getSelection().anchorNode; while (node && node.parentNode !== paper && node !== paper) node = node.parentNode; return node === paper ? null : node; };
      paper.addEventListener('input', () => {
        docs[doc] = [($('h1, h2, p, li', paper)?.textContent || paper.textContent).trim().slice(0, 40) || w.untitled, paper.innerHTML];
        list();
        const line = block();
        slash.hidden = line?.textContent.trim() !== '/';
        if (!slash.hidden && line.getBoundingClientRect) slash.style.top = `${Math.min(line.getBoundingClientRect().bottom - slash.parentNode.getBoundingClientRect().top + 4, slash.parentNode.clientHeight - 170)}px`;
      });
      paper.addEventListener('paste', event => { event.preventDefault(); document.execCommand('insertText', false, event.clipboardData.getData('text/plain')); });
      paper.addEventListener('click', event => { const li = event.target.closest('.todo li'); if (li && event.clientX < li.getBoundingClientRect().left + 28) { li.classList.toggle('checked'); docs[doc][1] = paper.innerHTML; } });
      slash.addEventListener('mousedown', event => event.preventDefault());
      slash.addEventListener('click', event => {
        const kind = event.target.dataset.block, line = block();
        if (!kind || !line) return;
        const inner = kind === 'todo' || kind === 'ul' ? make('ul', kind === 'todo' ? 'todo' : '', '<li><br></li>') : make(kind, '', '<br>');
        line.replaceWith(inner);
        const range = document.createRange();
        range.setStart(inner.querySelector('li') || inner, 0);
        getSelection().removeAllRanges(); getSelection().addRange(range);
        slash.hidden = true;
      });
      $('aside', box).addEventListener('click', event => {
        const button = event.target.closest('button');
        if (!button) return;
        if (button.classList.contains('new')) { docs.push([w.untitled, '<h1><br></h1><p><br></p>']); doc = docs.length - 1; } else doc = +button.dataset.doc;
        show();
        if (button.classList.contains('new')) paper.focus();
      });
      show();
    }
  }

  /* ---------- Search ---------- */
  function search() {
    $('.finder')?.remove();
    close();
    const box = make('div', 'finder', `<label>${icon('l-search')}<input type="text" placeholder="${w.finder}" aria-label="${w.search}" autocomplete="off"></label><ul></ul>`);
    const all = [['Halo notes', w.gApp, 'n-notes', notes], [w.captureArea, w.tool, 'n-screenshot', capture], [w.picker, w.tool, 'n-color', pipette],
      ...GROUPS.flatMap(([group, sign, pages]) => pages.map(([id, label]) => [label, `${w.settings}, ${group}`, sign, () => settings(id)])), ...tracks.map((song, i) => [song.title, song.artist, 'home', () => { state.track = i; state.at = 0; state.playing = true; open('media'); draw(); }])];
    let found = [], pick = 0;
    const list = $('ul', box), field = $('input', box);
    const show = () => { list.innerHTML = found.map(([name, kind, sign], i) => `<li><button type="button" class="${i === pick ? 'on' : ''}" data-at="${i}">${icon(sign)}<span>${text(name)}<small>${text(kind)}</small></span></button></li>`).join(''); };
    const look = () => {
      const plain = value => value.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
      const wanted = plain(field.value.trim());
      const sum = /^[\d\s.,+*/()%x-]+$/.test(wanted) && /\d\s*[+*/x-]\s*[\d(]/.test(wanted) ? count(wanted.replace(/x/g, '*').replace(/,/g, '.')) : null;
      found = all.filter(([name, kind]) => !wanted || plain(name + ' ' + kind).includes(wanted)).slice(0, sum === null ? 6 : 3);
      if (sum !== null) { const value = String(+sum.toFixed(8)).replace('.', w.comma); found.unshift([`= ${value}`, w.calculator, 'l-copy', () => { put(value); say(w.nCopied.replace('{x}', value)); }]); }
      pick = 0;
      show();
    };
    const go = i => { const item = found[i]; box.remove(); item?.[3](); };
    field.addEventListener('input', look);
    field.addEventListener('keydown', event => {
      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') { event.preventDefault(); pick = (pick + (event.key === 'ArrowDown' ? 1 : -1) + found.length) % Math.max(found.length, 1); show(); }
      if (event.key === 'Enter') go(pick);
    });
    list.addEventListener('click', event => { const button = event.target.closest('button'); if (button) go(+button.dataset.at); });
    layer.append(box);
    box.style.zIndex = ++top;
    look();
    field.focus({ preventScroll: true });
    setTimeout(() => addEventListener('pointerdown', function away(event) { if (!box.contains(event.target)) { box.remove(); removeEventListener('pointerdown', away); } }));
  }
  // + - * / and brackets, worked out by hand: the page allows no eval.
  function count(source) {
    const parts = source.match(/\d+(?:\.\d+)?|[-+*/()]/g) || [];
    let i = 0;
    const factor = () => {
      const part = parts[i++];
      if (part === '-') return -factor();
      if (part === '(') { const value = sum(); if (parts[i++] !== ')') throw 0; return value; }
      if (!/^\d/.test(part)) throw 0;
      return +part;
    };
    const product = () => { let value = factor(); while (parts[i] === '*' || parts[i] === '/') value = parts[i++] === '*' ? value * factor() : value / factor(); return value; };
    const sum = () => { let value = product(); while (parts[i] === '+' || parts[i] === '-') value = parts[i++] === '+' ? value + product() : value - product(); return value; };
    try { const value = sum(); return i === parts.length && Number.isFinite(value) ? value : null; } catch { return null; }
  }

  /* ---------- Capture and colour picker ---------- */
  let busy = false;
  function over(name, hint) {
    busy = true;
    close();
    const cover = make('div', `over ${name}`, `<p>${hint}</p>`);
    desk.append(cover);
    const end = () => { cover.remove(); busy = false; removeEventListener('keydown', escape, true); };
    const escape = event => { if (event.key === 'Escape') { event.stopPropagation(); end(); } };
    addEventListener('keydown', escape, true);
    cover.addEventListener('contextmenu', event => { event.preventDefault(); end(); });
    const at = event => { const r = desk.getBoundingClientRect(); return [event.clientX - r.left, event.clientY - r.top]; };
    return { cover, end, at };
  }
  function capture() {
    if (busy) return;
    const { cover, end, at } = over('shot', w.shotHint);
    cover.addEventListener('pointerdown', event => {
      event.preventDefault();
      cover.setPointerCapture(event.pointerId);
      const from = at(event), frame = make('div', 'frame');
      cover.append(frame);
      let size = [0, 0];
      cover.addEventListener('pointermove', e => {
        const to = at(e);
        size = [Math.abs(to[0] - from[0]), Math.abs(to[1] - from[1])];
        Object.assign(frame.style, { left: `${Math.min(from[0], to[0])}px`, top: `${Math.min(from[1], to[1])}px`, width: `${size[0]}px`, height: `${size[1]}px` });
        frame.dataset.size = `${Math.round(size[0])} × ${Math.round(size[1])}`;
      });
      cover.addEventListener('pointerup', () => {
        end();
        if (size[0] < 8 || size[1] < 8) return;
        state.clips.unshift({ kind: 'image', text: `${w.capture} ${Math.round(size[0])} × ${Math.round(size[1])}` });
        draw();
        say(w.shotDone, 'l-image');
      }, { once: true });
    }, { once: true });
  }
  const hex = ([r, g, b]) => '#' + [r, g, b].map(value => Math.round(value).toString(16).padStart(2, '0')).join('').toUpperCase();
  function pipette() {
    if (busy) return;
    const { cover, end, at } = over('pick', w.pickHint);
    const lens = make('div', 'lens', '<b></b>');
    cover.append(lens);
    let color = '#1F9D6B';
    const read = event => {
      const [x, y] = at(event);
      for (const node of document.elementsFromPoint(event.clientX, event.clientY)) {
        if (cover.contains(node)) continue;
        const style = getComputedStyle(node);
        const value = node.closest('svg') ? style.fill : style.backgroundColor;
        const parts = value.match(/[\d.]+/g);
        if (/^rgb/.test(value) && (parts.length < 4 || +parts[3] === 1)) { color = hex(parts.slice(0, 3).map(Number)); break; }
      }
      Object.assign(lens.style, { left: `${x}px`, top: `${y}px`, background: color });
      $('b', lens).textContent = color;
    };
    cover.addEventListener('pointermove', read);
    cover.addEventListener('pointerdown', event => event.preventDefault());
    cover.addEventListener('click', event => {
      read(event);
      end();
      state.colors = [color, ...state.colors.filter(other => other !== color)].slice(0, 6);
      state.clips.unshift({ kind: 'pipette', text: color, color });
      put(color);
      draw();
      say(w.nCopied.replace('{x}', color), 'l-pipette');
    });
  }

  /* ---------- Keys, clock, size ---------- */
  let near = true;
  new IntersectionObserver(([entry]) => { near = entry.isIntersecting; }, { threshold: .2 }).observe(desk);
  addEventListener('keydown', event => {
    if (event.key === 'Escape') { if ($('.finder')) $('.finder').remove(); else if (state.page) close(); return; }
    if (!near) return;
    const run = event.ctrlKey && event.altKey ? { KeyS: capture, KeyC: pipette, KeyH: () => settings('productivity') }[event.code] : event.altKey && event.code === 'Space' ? search : null;
    if (run) { event.preventDefault(); run(); }
  });
  setInterval(() => { if (!document.hidden) tick(); }, 1000);
  new ResizeObserver(shape).observe(desk);
  desk.classList.add('live');
  draw();
  if (!still) {
    // It opens once by itself, so that people see that it does.
    setTimeout(() => { if (!state.page && !wins.size) { open('media'); if (!notch.matches(':hover')) closeTimer = setTimeout(close, touch ? 6000 : 4500); } }, 900);
  }
})();
