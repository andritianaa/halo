// The page works without any of this; the script only makes it move.
const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

// A language chosen by hand wins over the browser's (nginx.conf reads this).
for (const link of document.querySelectorAll('.langs a')) link.addEventListener('click', () => {
  document.cookie = `lang=${link.hreflang}; path=/; max-age=31536000; samesite=lax; secure`;
});
document.addEventListener('click', event => {
  const menu = document.querySelector('.langs[open]');
  if (menu && !menu.contains(event.target)) menu.open = false;
});

// Parts of the page rise a little the first time they are seen.
if (!still && 'IntersectionObserver' in window) {
  const parts = document.querySelectorAll(':is(.home, .notes) main > section:not(.hero, .sheet) :is(h2, .card, .choose, .shown, .compare, .hands li, .rows > p, dl > div, .index li, .note-app li, .group, .field > img, details, .actions)');
  const seen = new IntersectionObserver(entries => {
    let delay = 0;
    for (const entry of entries) if (entry.isIntersecting) {
      entry.target.style.transitionDelay = `${Math.min(delay++, 6) * 70}ms`;
      entry.target.classList.remove('waiting');
      seen.unobserve(entry.target);
    }
  }, { rootMargin: '0px 0px -8% 0px' });
  for (const part of parts) if (part.getBoundingClientRect().top > innerHeight) {
    part.classList.add('rises', 'waiting');
    seen.observe(part);
  }
}

// Installations and downloads, at the foot of every page (server/stats). Without them, nothing shows.
{
  const places = document.querySelectorAll("[data-count]");
  if (places.length) {
    fetch("/stats/downloads.json")
      .then((answer) => (answer.ok ? answer.json() : Promise.reject()))
      .then((numbers) => {
        for (const place of places) {
          const number = numbers[place.dataset.count];
          if (!(number > 1)) continue;
          place.querySelector("b").textContent = number.toLocaleString(document.documentElement.lang);
          place.hidden = false;
        }
      })
      .catch(() => {});
  }
}
