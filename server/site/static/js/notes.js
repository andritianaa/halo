// A small working model of Halo notes, for the desktop of the home page and for its own page.
// Nothing typed here leaves the page.
const haloNotes = (() => {
  const text = value => value.replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
  const icon = name => `<i class="i i-${name}"></i>`;

  const html = (w, closes) => `<aside><div data-side></div><button type="button" class="new">${icon('l-plus')}${w.newNote}</button></aside><div class="main"><header data-grip><span></span>${closes ? `<button type="button" class="round" data-close aria-label="${w.close}">${icon('l-x')}</button>` : ''}</header><div class="paper" contenteditable="true" role="textbox" aria-multiline="true" aria-label="${w.noteText}" spellcheck="false"></div><div class="slash" hidden>${[['h1', w.heading], ['h2', w.subheading], ['todo', w.todo], ['ul', w.bullets]].map(([id, label]) => `<button type="button" data-block="${id}">${label}</button>`).join('')}</div></div>`;

  function start(box, w) {
    const $ = selector => box.querySelector(selector);
    const docs = w.notes.map(each => [...each]), paper = $('.paper'), slash = $('.slash');
    let doc = 0;
    box.dataset.ready = 1;
    const list = () => {
      $('[data-side]').innerHTML = docs.map(([name], i) => `<button type="button" data-doc="${i}" ${i === doc ? 'aria-current="true"' : ''}>${icon('l-file')}${text(name)}</button>`).join('');
      $('header span').textContent = docs[doc][0];
    };
    const show = () => { paper.innerHTML = docs[doc][1]; slash.hidden = true; list(); };
    // The line of the page the caret is in.
    const block = () => {
      let node = getSelection().anchorNode;
      while (node && node.parentNode !== paper && node !== paper) node = node.parentNode;
      return node === paper ? null : node;
    };
    paper.addEventListener('input', () => {
      docs[doc] = [(paper.querySelector('h1, h2, p, li')?.textContent || paper.textContent).trim().slice(0, 40) || w.untitled, paper.innerHTML];
      list();
      const line = block();
      slash.hidden = line?.textContent.trim() !== '/';
      if (!slash.hidden && line.getBoundingClientRect) slash.style.top = `${Math.min(line.getBoundingClientRect().bottom - slash.parentNode.getBoundingClientRect().top + 4, slash.parentNode.clientHeight - 170)}px`;
    });
    paper.addEventListener('paste', event => { event.preventDefault(); document.execCommand('insertText', false, event.clipboardData.getData('text/plain')); });
    paper.addEventListener('click', event => {
      const li = event.target.closest('.todo li');
      if (li && event.clientX < li.getBoundingClientRect().left + 28) { li.classList.toggle('checked'); docs[doc][1] = paper.innerHTML; }
    });
    slash.addEventListener('mousedown', event => event.preventDefault());
    slash.addEventListener('click', event => {
      const kind = event.target.dataset.block, line = block();
      if (!kind || !line) return;
      const listed = kind === 'todo' || kind === 'ul';
      const inner = Object.assign(document.createElement(listed ? 'ul' : kind), { className: kind === 'todo' ? 'todo' : '', innerHTML: listed ? '<li><br></li>' : '<br>' });
      line.replaceWith(inner);
      const range = document.createRange();
      range.setStart(inner.querySelector('li') || inner, 0);
      getSelection().removeAllRanges(); getSelection().addRange(range);
      slash.hidden = true;
    });
    $('aside').addEventListener('click', event => {
      const button = event.target.closest('button');
      if (!button) return;
      const fresh = button.classList.contains('new');
      if (fresh) { docs.push([w.untitled, '<h1><br></h1><p><br></p>']); doc = docs.length - 1; } else doc = +button.dataset.doc;
      show();
      if (fresh) paper.focus();
    });
    show();
  }

  // Its own page: the window at the top, and the line between the light and the dark look.
  const page = document.querySelector('[data-notes]');
  if (page) {
    const w = JSON.parse(document.getElementById('desk-words').textContent);
    page.innerHTML = html(w);
    start(page, w);
  }
  const line = document.querySelector('.day input');
  if (line) {
    const move = () => line.parentNode.style.setProperty('--at', `${line.value}%`);
    line.addEventListener('input', move);
    move();
  }
  return { html, start };
})();
