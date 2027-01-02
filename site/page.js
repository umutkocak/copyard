// What the page does besides being read: it finds the right download, keeps what is copied, and lets a
// visitor stop the moving pictures.
(() => {
  const all = (selector, inside = document) => [...inside.querySelectorAll(selector)];
  const calm = matchMedia('(prefers-reduced-motion: reduce)');

  // The download for this computer or phone.

  const FILES = 'https://github.com/umutkocak/copyard/releases/latest/download/Copyard-';
  const system = (() => {
    const says = `${navigator.userAgentData?.platform || navigator.platform} ${navigator.userAgent}`;
    if (/android/i.test(says)) return { key: 'android', name: 'Android', file: 'android-arm64.apk' };
    if (/iphone|ipad|cros/i.test(says) || (/mac/i.test(says) && navigator.maxTouchPoints > 1)) return null;
    if (/win/i.test(says)) return { key: 'windows', name: 'Windows', file: 'windows-x64-setup.exe' };
    if (/mac/i.test(says)) return { key: 'macos', name: 'macOS', file: 'macos-universal.dmg' };
    if (/linux|x11/i.test(says)) return { key: 'linux', name: 'Linux', file: 'linux-x64.AppImage' };
    return null;
  })();
  if (system) {
    for (const button of all('[data-get]')) {
      button.textContent = `Download for ${system.name}`;
      button.href = FILES + system.file;
    }
    document.querySelector(`.system.${system.key}`)?.classList.add('yours');
  }

  // The sign at the top of the screen.

  const island = document.getElementById('island');
  let leaving;
  function say(head, body, action) {
    clearTimeout(leaving);
    island.textContent = '';
    const words = document.createElement('p');
    const bold = document.createElement('b');
    bold.textContent = head;
    words.append(bold, body);
    const pocket = Object.assign(new Image(34, 34), { src: 'media/copyard.svg', alt: '' });
    island.append(pocket, words);
    if (action) {
      const button = document.createElement('button');
      button.textContent = action.name;
      button.addEventListener('click', () => { hide(); action.run(); });
      island.append(button);
    }
    island.classList.add('here');
    leaving = setTimeout(hide, 4200);
  }
  const hide = () => island.classList.remove('here');
  island.addEventListener('pointerenter', () => clearTimeout(leaving));
  island.addEventListener('pointerleave', () => { leaving = setTimeout(hide, 1200); });

  // What is copied on this page lands in the panel.

  const panel = document.getElementById('panel');
  function keep(text, isCode) {
    const head = window.copyard.take?.(text, isCode);
    if (!head) return;
    const { bottom } = panel.getBoundingClientRect();
    say(head, 'It is in the pocket now', bottom < 200 && {
      name: 'Show', run: () => panel.scrollIntoView({ block: 'start' }),
    });
  }
  document.addEventListener('copy', () => {
    const selection = getSelection();
    if (!selection.toString().trim() || document.activeElement?.matches('input')) return;
    const place = selection.anchorNode?.parentElement;
    keep(selection.toString(), Boolean(place?.closest('pre, code')));
  });
  window.copyard = { ...window.copyard, say, keep };

  for (const code of all('pre')) {
    const button = document.createElement('button');
    button.className = 'copy';
    button.textContent = 'Copy';
    button.addEventListener('click', async () => {
      const text = code.querySelector('code').textContent;
      try {
        await navigator.clipboard.writeText(text);
        keep(text, true);
      } catch {
        getSelection().selectAllChildren(code.querySelector('code'));
      }
    });
    code.append(button);
  }
  for (const button of all('[data-say]')) {
    button.addEventListener('click', () => {
      panel.scrollIntoView({ block: 'start' });
      setTimeout(() => window.copyard.type?.(button.dataset.say), calm.matches ? 0 : 500);
    });
  }

  // One of several.

  for (const tabs of all('[data-tabs]')) {
    const names = all('[role="tab"]', tabs);
    const choose = (chosen, focus) => {
      for (const name of names) {
        const is = name === chosen;
        name.setAttribute('aria-selected', is);
        name.tabIndex = is ? 0 : -1;
        document.getElementById(name.getAttribute('aria-controls')).hidden = !is;
      }
      if (focus) chosen.focus();
    };
    for (const name of names) name.addEventListener('click', () => choose(name));
    tabs.addEventListener('keydown', event => {
      const at = names.indexOf(document.activeElement);
      const by = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key];
      if (at < 0 || !by) return;
      event.preventDefault();
      choose(names[(at + by + names.length) % names.length], true);
    });
    choose(names[0]);
  }

  // A moving picture can be stopped.

  for (const film of all('.film')) {
    const parts = all('source, img', film).filter(part => !part.media?.includes('reduced-motion'));
    const button = document.createElement('button');
    button.className = 'hold';
    const label = () => {
      const stopped = film.classList.contains('stopped');
      button.setAttribute('aria-label', stopped ? 'Play this picture' : 'Stop this picture');
    };
    button.addEventListener('click', () => {
      const stop = film.classList.toggle('stopped');
      for (const part of parts) {
        const name = part.localName === 'img' ? 'src' : 'srcset';
        const file = part.getAttribute(name);
        part.setAttribute(name, stop ? file.replace('.webp', '-still.webp') : file.replace('-still', ''));
      }
      label();
    });
    label();
    film.after(button);
  }

  // The name at the end is sewn once the place for it is seen. The name itself has no size until then.
  new IntersectionObserver(([entry], watch) => {
    if (!entry.isIntersecting) return;
    document.querySelector('.name').classList.add('sewn');
    watch.disconnect();
  }, { threshold: .4 }).observe(document.querySelector('footer'));
})();
