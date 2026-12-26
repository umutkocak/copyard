// A small working model of the panel, for the top of the page. It has invented clips, and it takes in
// what a visitor copies on this page. Everything stays in the page.
(() => {
  const root = document.getElementById('panel');
  if (!root) return;

  const HOUR = 60;
  const APPS = {
    notes: 'Notes', browser: 'Browser', editor: 'Editor', design: 'Design', chat: 'Chat',
    sheets: 'Sheets', terminal: 'Terminal', files: 'Files', mail: 'Mail', page: 'This page',
  };
  const FOLDERS = {
    work: { name: 'Work' },
    invoices: { name: 'Invoices', within: 'work' },
    recipes: { name: 'Recipes' },
    snippets: { name: 'Snippets' },
  };
  const TABS = [
    ['all', 'All'], ['text', 'Text', 'text-t'], ['link', 'Links', 'link'], ['image', 'Images', 'image'],
    ['code', 'Code', 'code'], ['files', 'Files', 'files'], ['color', 'Colors', 'color'],
  ];
  const RUST = `pub fn open(dir: &Path) -> Result<Store> {
    let connection = Connection::open(dir.join("clips.db"))?;
    connection.pragma_update(None, "journal_mode", "wal")?;
    migrate(&connection)?;
    Ok(Store { connection })
}`;
  const SQL = `SELECT kind, COUNT(*) AS clips
FROM clip
WHERE deleted_at IS NULL
GROUP BY kind
ORDER BY clips DESC;`;

  // `ago` counts minutes on the first day, `clock` is the time on the days before.
  const clips = [
    { app: 'notes', ago: 0, kind: 'text', suggest: 'recipes',
      text: 'Lentil soup\nRed lentils, an onion, a carrot and a spoon of cumin. Simmer for 25 minutes, finish with lemon and mint butter.' },
    { app: 'browser', ago: 2, kind: 'link', text: 'https://github.com/umutkocak/copyard' },
    { app: 'editor', ago: 9, kind: 'code', language: 'Rust', folder: 'snippets', text: RUST },
    { app: 'design', ago: 24, kind: 'color', text: '#0F7B5C', pinned: true },
    { app: 'design', ago: 41, kind: 'image', text: 'Weekend hike', facts: '1280 × 800 · 96 KB' },
    { app: 'chat', ago: 58, kind: 'text', folder: 'work',
      text: "Can you send the revised quote before Thursday? The client wants to compare it with last year's numbers." },
    { app: 'browser', ago: 3 * HOUR, kind: 'text', pinned: true, site: 'openstreetmap.org',
      text: 'Galata Tower, Bereketzade, İstanbul' },
    { app: 'sheets', ago: 4 * HOUR, kind: 'text',
      text: 'Region\tQ3\tQ4\nNorth\t41,200\t47,950\nSouth\t38,700\t44,100\nWest\t52,300\t58,400' },
    { app: 'terminal', ago: 5 * HOUR, kind: 'text', secret: true, text: '' },
    { app: 'files', ago: 6 * HOUR, kind: 'files',
      text: 'Q4 report.xlsx\nBudget 2027.xlsx\nInvoices.zip' },
    { app: 'notes', day: 1, clock: '20:52', kind: 'text', title: 'Shopping',
      text: 'Oat milk, eggs, basil, lemons, sourdough, dark chocolate' },
    { app: 'browser', day: 1, clock: '20:22', kind: 'text', site: 'en.wikipedia.org',
      text: 'Linen is a textile made from the fibers of the flax plant.' },
    { app: 'chat', day: 1, clock: '20:12', kind: 'link', text: 'https://example.com/spring/press-kit' },
    { app: 'browser', day: 1, clock: '19:52', kind: 'link', folder: 'snippets', text: 'https://docs.rs/gpui' },
    { app: 'mail', day: 1, clock: '18:52', kind: 'email', folder: 'work', text: 'press@example.org' },
    { app: 'chat', day: 1, clock: '17:52', kind: 'phone', text: '+1 (415) 555-0132' },
    { app: 'editor', day: 2, clock: '16:05', kind: 'code', language: 'SQL', folder: 'snippets', text: SQL },
    { app: 'terminal', day: 3, clock: '11:40', kind: 'code', language: 'Shell', folder: 'snippets',
      text: 'git log --oneline --graph --decorate -20' },
    { app: 'mail', day: 4, clock: '09:15', kind: 'text', folder: 'invoices',
      text: 'Invoice 2026-118\nDue on 15 January, reference CY-118.' },
    { app: 'browser', day: 6, clock: '22:31', kind: 'link', folder: 'recipes',
      text: 'https://en.wikipedia.org/wiki/Sourdough' },
    { app: 'notes', day: 9, clock: '15:20', kind: 'text', folder: 'recipes',
      text: 'Iced lime tea\nBrew two bags for four minutes, add lime and honey, cool, pour over ice.' },
  ];
  clips.forEach((clip, id) => { clip.id = id; });
  // The newest one first.
  const order = [...clips];
  const started = Date.now();
  const state = { tab: 'all', place: 'latest', words: '', chosen: 0 };

  // Small helpers.

  const escape = text => text.replace(/[&<>"]/g, sign => `&#${sign.charCodeAt()};`);
  const icon = (name, more = '') => {
    const box = /^(check|chevron)/.test(name) ? 16 : 20;
    return `<svg class="i ${more}" viewBox="0 0 ${box} ${box}" aria-hidden="true"><path d="${ICONS[name]}"/></svg>`;
  };
  const folderIcon = name =>
    `<svg class="i folder ${name}" viewBox="0 0 20 20" aria-hidden="true"><path d="${ICONS['folder-back']}"/><path d="${ICONS['folder-front']}"/></svg>`;
  const appIcon = app =>
    `<img class="app" src="media/${app === 'page' ? 'copyard-small.svg' : `apps/${app}.png`}" alt="" width="30" height="30" draggable="false">`;
  const count = (number, word) => `${number} ${word}${number === 1 ? '' : 's'}`;
  const host = link => link.replace(/^https?:\/\/(www\.)?/, '').replace(/\/$/, '');

  const minutes = clip => clip.at ? Math.floor((Date.now() - clip.at) / 60000)
    : clip.ago + Math.floor((Date.now() - started) / 60000);
  function age(clip) {
    if (clip.day) return clip.clock;
    const past = minutes(clip);
    return past < 1 ? 'now' : past < HOUR ? `${past} min` : `${Math.floor(past / HOUR)} h`;
  }
  function dayName(clip) {
    if (!clip.day) return 'Today';
    if (clip.day === 1) return 'Yesterday';
    const date = new Date(started - clip.day * 86400000);
    return clip.day < 7 ? date.toLocaleDateString('en-GB', { weekday: 'long' })
      : date.toLocaleDateString('en-GB', { day: 'numeric', month: 'long' });
  }

  /// The first line in bold, and what follows it.
  function parts(clip) {
    if (clip.secret) return ['••••••••••••', ''];
    if (clip.title) return [clip.title, clip.text];
    if (clip.kind === 'link') return [host(clip.text), ''];
    if (clip.kind === 'files') {
      const [first, ...others] = clip.text.split('\n');
      return [first, others.join(', ')];
    }
    const [first, ...rest] = clip.text.split('\n').filter(line => line.trim());
    if (rest.length) return [first, rest.slice(0, 2).join(clip.text.includes('\t') ? '\n' : ' ')];
    // A long line is cut after its first sentence.
    const sentence = first.length > 60 && first.match(/^.{12,70}?[.?!](?=\s)/);
    return sentence ? [sentence[0], first.slice(sentence[0].length + 1)] : [first, ''];
  }
  function facts(clip) {
    const lines = clip.text.split('\n').length;
    if (clip.facts) return clip.facts;
    if (clip.secret) return 'Looks like a password or key';
    if (clip.kind === 'files') return count(lines, 'file');
    if (clip.kind === 'code') return `${clip.language || 'Code'} · ${count(lines, 'line')}`;
    if (clip.kind === 'text') return `Text · ${lines > 1 ? count(lines, 'line') : count(clip.text.length, 'character')}`;
    return { link: 'Link', color: 'Color', email: 'Email', phone: 'Phone' }[clip.kind];
  }
  function kindName(clip) {
    if (clip.kind === 'files') return count(clip.text.split('\n').length, 'file');
    if (clip.kind === 'code') return clip.language ? `${clip.language} code` : 'Code';
    return {
      text: 'Text', link: 'Link', color: 'Color', image: 'Image', email: 'Email address', phone: 'Phone number',
    }[clip.kind];
  }

  /// Colours for code, good enough for the few pieces in here.
  function colored(code) {
    const parts = /("[^"]*")|\b(pub|fn|let|SELECT|FROM|WHERE|GROUP|ORDER|BY|AS|IS|NULL|DESC|COUNT)\b|\b([A-Z]\w*)|\b([a-z_]\w*)(?=\()/g;
    let html = '', end = 0;
    for (const found of code.matchAll(parts)) {
      const name = found[1] ? 'string' : found[2] ? 'word' : found[3] ? 'type' : 'call';
      html += `${escape(code.slice(end, found.index))}<b class="${name}">${escape(found[0])}</b>`;
      end = found.index + found[0].length;
    }
    return html + escape(code.slice(end));
  }

  // The search. It looks for the words first, and for what they say if no clip has them.

  const NAMES = [
    [/^(links?|urls?|websites?)$/, 'link'], [/^(images?|pictures?|photos?|screenshots?)$/, 'image'],
    [/^(code|snippets? of code)$/, 'code'], [/^(files?|documents?)$/, 'files'],
    [/^colou?rs?$/, 'color'], [/^(texts?|notes?)$/, 'text'], [/^e-?mails?$/, 'email'],
    [/^(phones?|numbers?)$/, 'phone'], [/^(clips?|things?|everything|all)$/, ''],
  ];
  const PLURAL = {
    link: 'links', image: 'images', code: 'pieces of code', files: 'files', color: 'colors', text: 'texts',
    email: 'email addresses', phone: 'phone numbers', '': 'clips',
  };
  const ONE = {
    link: 'link', image: 'image', code: 'piece of code', files: 'clip with files', color: 'color',
    text: 'text', email: 'email address', phone: 'phone number', '': 'clip',
  };
  function understand(words) {
    const meaning = { kind: '' };
    let known = 0;
    let rest = words.toLowerCase().trim().replace(/\s+/g, ' ');
    const take = (pattern, use) => {
      rest = rest.replace(pattern, (...found) => (use(found), known += 1, ' ')).replace(/\s+/g, ' ').trim();
    };
    take(/\b(from |of )?(yesterday|today|last week|this week)\b/, found => { meaning.time = found[2]; });
    for (const [key, name] of Object.entries(APPS)) {
      if (key !== 'files') take(new RegExp(`\\b(from|in) (the )?${name.toLowerCase()}\\b`), () => { meaning.app = key; });
    }
    for (const [key, folder] of Object.entries(FOLDERS)) {
      take(new RegExp(`\\b(in|from) (the folder )?${folder.name.toLowerCase()}\\b`), () => { meaning.folder = key; });
    }
    take(/\bpinned\b/, () => { meaning.pinned = true; });
    const left = rest.split(' ').filter(word => word && !/^(the|my|a|an|i|copied|show|me)$/.test(word));
    if (left.length === 1) {
      const name = NAMES.find(([pattern]) => pattern.test(left[0]));
      if (name) { meaning.kind = name[1]; known += 1; left.pop(); }
    }
    return known && !left.length ? meaning : null;
  }
  const fits = (clip, meaning) =>
    (!meaning.kind || clip.kind === meaning.kind)
    && (!meaning.app || clip.app === meaning.app)
    && (!meaning.folder || inFolder(clip, meaning.folder))
    && (!meaning.pinned || clip.pinned)
    && (!meaning.time || { yesterday: clip.day === 1, today: !clip.day }[meaning.time]
      || (/week/.test(meaning.time) && (clip.day || 0) < 7));
  const inFolder = (clip, folder) =>
    clip.folder === folder || (clip.folder && FOLDERS[clip.folder].within === folder);
  function sentence(meaning, one) {
    const from = [meaning.time, meaning.app && APPS[meaning.app]].filter(Boolean);
    return (one ? 'This is the only ' : 'These are ') + (meaning.pinned ? 'pinned ' : '')
      + (one ? ONE : PLURAL)[meaning.kind]
      + (meaning.folder ? ` in ${FOLDERS[meaning.folder].name}` : '')
      + (from.length > 1 ? ` from ${from[0]}, copied in ${from[1]}` : from.length ? ` from ${from[0]}` : '') + '.';
  }

  const PLACES = {
    latest: () => true, today: clip => !clip.day, yesterday: clip => clip.day === 1,
    week: clip => (clip.day || 0) < 7, pinned: clip => clip.pinned,
  };
  const inPlace = (clip, place) => place.startsWith('app-') ? clip.app === place.slice(4)
    : place in PLACES ? PLACES[place](clip) : inFolder(clip, place);

  function find() {
    const here = order.filter(clip => inPlace(clip, state.place)
      && (state.tab === 'all' || clip.kind === state.tab
        || (state.tab === 'text' && ['email', 'phone'].includes(clip.kind))));
    const typed = state.words.trim();
    if (!typed) return { shown: here };
    const words = typed.toLowerCase().split(/\s+/);
    const found = here.filter(clip => {
      const all = [clip.title, clip.secret ? '' : clip.text, clip.site, clip.folder].join(' ').toLowerCase();
      return words.every(word => all.includes(word));
    });
    if (found.length) return { shown: found, words };
    const meaning = understand(typed);
    const meant = meaning ? here.filter(clip => fits(clip, meaning)) : [];
    return { shown: meant, words, answer: meant.length ? sentence(meaning, meant.length === 1) : '' };
  }

  // Drawing.

  const mark = (text, words = []) => {
    const known = words.filter(word => word.length > 1).map(word => word.replace(/[^\p{L}\p{N}]/gu, '\\$&'));
    if (!known.length) return escape(text);
    return text.split(new RegExp(`(${known.join('|')})`, 'gi'))
      .map((part, index) => index % 2 ? `<mark>${escape(part)}</mark>` : escape(part)).join('');
  };

  function card(clip, words, number) {
    const [head, body] = parts(clip);
    let text;
    if (clip.kind === 'code') {
      const code = clip.text.split('\n').slice(0, 3).join('\n');
      text = `<code class="code">${words ? mark(code, words) : colored(code)}</code>`;
    } else if (clip.kind === 'image') {
      text = '<img class="thumb" src="media/dusk.webp" alt="Hills at dusk" width="176" height="110" draggable="false">';
    } else {
      const dot = clip.kind === 'color' ? `<i class="swatch" style="background:${escape(clip.text)}"></i>` : '';
      text = `<span class="head">${dot}${mark(head, words)}</span>`;
      if (body) text += `<span class="body">${mark(body, words)}</span>`;
    }
    const folder = clip.folder
      ? `<span class="in"><i class="dot ${clip.folder}"></i>${FOLDERS[clip.folder].name}</span>` : '';
    const suggest = clip.suggest
      ? `<button class="suggest" data-file="${clip.id}" tabindex="-1" title="Move to ${FOLDERS[clip.suggest].name}">${icon('sparkle')}${FOLDERS[clip.suggest].name}</button>` : '';
    const site = clip.site ? `<span class="in">${icon('globe')}${clip.site}</span>` : '';
    const pin = clip.pinned ? icon('pin-filled', 'pinned') : '';
    return `<div class="clip" role="option" id="clip-${clip.id}" data-clip="${clip.id}" aria-selected="${clip.id === state.chosen}">
      ${appIcon(clip.app)}<kbd class="number">${number <= 9 ? number : ''}</kbd>
      <span class="what">${text}<span class="facts-line"><span>${facts(clip)}</span>${site}${folder}${suggest}${pin}</span></span>
      <time>${age(clip)}</time></div>`;
  }

  function side() {
    const row = (place, name, sign, level = 0) =>
      `<button class="spot l${level} ${place}" data-place="${place}" aria-pressed="${state.place === place}">${sign}<span>${name}</span><span class="count">${clips.filter(clip => inPlace(clip, place)).length}</span></button>`;
    const apps = [...new Set(clips.map(clip => clip.app))].slice(0, 6);
    return `<div class="spots">
      ${row('latest', 'Latest', icon('history'))}
      ${row('today', 'Today', '', 1)}${row('yesterday', 'Yesterday', '', 1)}${row('week', 'Last 7 days', '', 1)}
      ${row('pinned', 'Pinned', icon('pin-filled', 'pinned'))}
      <p class="label">Folders</p>
      ${row('work', 'Work', folderIcon('work'))}${row('invoices', 'Invoices', folderIcon('invoices'), 1)}
      ${row('recipes', 'Recipes', folderIcon('recipes'))}${row('snippets', 'Snippets', folderIcon('snippets'))}
      <p class="label apps-label">Apps</p>
      <div class="apps">${apps.map(app =>
        `<button data-place="app-${app}" aria-pressed="${state.place === `app-${app}`}" aria-label="Clips from ${APPS[app]}" title="${APPS[app]}">${appIcon(app)}</button>`).join('')}</div>
    </div>
    <div class="tools" aria-hidden="true">${['settings', 'stack', 'screenshot', 'pause', 'sidebar'].map(name => icon(name)).join('')}</div>`;
  }

  function details(clip) {
    if (!clip) return '';
    let look;
    if (clip.secret) {
      look = `<div class="look secret">${icon('lock')}<p>This looks like a password or key. It is hidden, and erased in 19 hours unless you pin it.</p></div>`;
    } else if (clip.kind === 'image') {
      look = '<div class="look"><img src="media/dusk.webp" alt="Hills at dusk" width="286" height="179"></div>';
    } else if (clip.kind === 'color') {
      look = `<div class="look"><i class="paint" style="background:${escape(clip.text)}"></i></div>`;
    } else if (clip.kind === 'files') {
      look = `<div class="look">${clip.text.split('\n').map(name => `<p class="file">${icon('document')}${escape(name)}</p>`).join('')}</div>`;
    } else if (clip.kind === 'code') {
      look = `<code class="look code">${colored(clip.text)}</code>`;
    } else {
      look = `<div class="look">${escape(clip.text)}</div>`;
    }
    const size = new Blob([clip.text]).size;
    const words = clip.text.split(/\s+/).filter(Boolean).length;
    const lines = [['Type', kindName(clip)]];
    if (clip.site) lines.push(['From', clip.site]);
    if (clip.kind === 'image') lines.push(['Size', '96 KB'], ['Words in it', clip.text]);
    else if (!clip.secret && clip.kind !== 'files') {
      lines.push(['Length', `${count(clip.text.length, 'character')}, ${count(words, 'word')}`], ['Size', `${size} B`]);
    }
    const when = clip.day ? '' : new Date(Date.now() - minutes(clip) * 60000).toTimeString().slice(0, 5);
    lines.push(['Copied', `${dayName(clip)}, ${clip.clock || when}`]);
    if (clip.folder) lines.push(['Folder', `<i class="dot ${clip.folder}"></i>${FOLDERS[clip.folder].name}`]);
    const ago = clip.day ? dayName(clip).toLowerCase().replace(/^(?!yesterday)/, 'on ')
      : age(clip) === 'now' ? 'just now' : `${age(clip)} ago`;
    return `<div class="who">${appIcon(clip.app)}<span><b>${kindName(clip)}</b><small>${APPS[clip.app]} · ${ago}</small></span></div>
      ${look}
      <div class="acts"><button class="paste" data-do="paste"${clip.secret ? ' disabled' : ''}>${icon('paste')}Paste<span class="key">↵</span></button>
        <button data-do="pin" aria-pressed="${Boolean(clip.pinned)}" aria-label="${clip.pinned ? 'Unpin' : 'Pin'}" title="${clip.pinned ? 'Unpin' : 'Pin'}">${icon(clip.pinned ? 'pin-filled' : 'pin', clip.pinned ? 'pinned' : '')}</button>
        <span aria-hidden="true">${icon('plain')}</span><span aria-hidden="true">${icon('edit')}</span><span aria-hidden="true">${icon('folder-add')}</span><span aria-hidden="true">${icon('more')}</span></div>
      <dl><dt class="label">Details</dt>${lines.map(([name, value]) => `<div><dt>${name}</dt><dd>${name === 'Folder' ? value : escape(value)}</dd></div>`).join('')}</dl>`;
  }

  root.innerHTML = `
    <div class="tabs" role="group" aria-label="Type">${TABS.map(([key, name, sign]) =>
      `<button data-tab="${key}">${sign ? icon(sign) : ''}${name}</button>`).join('')}</div>
    <div class="panes">
      <div class="pane side"></div>
      <div class="pane list">
        <div class="find">${icon('search')}<input type="text" inputmode="search" enterkeyhint="search" placeholder="Search clips" aria-label="Search the clips" autocomplete="off" autocapitalize="off" spellcheck="false">
          <button class="clear" data-do="clear" aria-label="Clear the search" hidden>${icon('dismiss')}</button>
          <span aria-hidden="true">${icon('filter')}${icon('pin')}${icon('more')}</span></div>
        <div class="answer" role="status"></div>
        <div class="clips" role="listbox" aria-label="Clips" tabindex="0"></div>
        <div class="foot"><span class="total"></span><span class="keys" aria-hidden="true"><kbd>↵</kbd> Paste <kbd>Shift</kbd><kbd>↵</kbd> Plain</span></div>
      </div>
      <div class="pane details"></div>
    </div>`;
  const at = selector => root.querySelector(selector);
  const [sidePane, answer, list, detail, input, clear] =
    ['.side', '.answer', '.clips', '.details', 'input', '.clear'].map(at);
  let shown = [];

  /// What stands in an empty list.
  function nothing() {
    const words = state.words.trim();
    const narrowed = state.place !== 'latest' || state.tab !== 'all';
    const [title, hint] = words
      ? [`Nothing found for “${escape(words)}”`, narrowed ? 'Only a part of your clips was searched.' : 'Try fewer letters.']
      : ['No clips of this type', 'Choose another type above.'];
    return `<p class="none">${icon('search')}<b>${title}</b>${hint}</p>`;
  }

  function draw({ keep = true } = {}) {
    const found = find();
    shown = found.shown;
    if (!shown.some(clip => clip.id === state.chosen)) state.chosen = shown.length ? shown[0].id : -1;
    for (const tab of root.querySelectorAll('[data-tab]')) {
      tab.setAttribute('aria-pressed', tab.dataset.tab === state.tab);
    }
    sidePane.innerHTML = side();
    answer.innerHTML = found.answer
      ? `${icon('sparkle')}<span><span>Nothing contains “${escape(state.words.trim())}”.</span><b>${found.answer}</b></span>` : '';
    let day = '';
    list.innerHTML = shown.map((clip, index) => {
      const name = dayName(clip);
      const title = name === day ? '' : `<p class="day">${name}</p>`;
      day = name;
      return title + card(clip, found.answer ? [] : found.words, index + 1);
    }).join('') || nothing();
    if (!keep) list.scrollTop = 0;
    detail.innerHTML = details(clips[state.chosen]);
    list.setAttribute('aria-activedescendant', state.chosen < 0 ? '' : `clip-${state.chosen}`);
    at('.total').textContent = count(shown.length, 'clip');
    clear.hidden = !state.words;
  }

  function choose(id) {
    if (id === state.chosen) return;
    list.querySelector('[aria-selected="true"]')?.setAttribute('aria-selected', false);
    state.chosen = id;
    const row = list.querySelector(`#clip-${id}`);
    row.setAttribute('aria-selected', true);
    list.setAttribute('aria-activedescendant', row.id);
    detail.innerHTML = details(clips[id]);
    // Only the list moves, not the page.
    const [top, bottom] = [row.offsetTop - list.offsetTop, row.offsetTop - list.offsetTop + row.offsetHeight];
    if (top < list.scrollTop + 26) list.scrollTop = top - 26;
    if (bottom > list.scrollTop + list.clientHeight) list.scrollTop = bottom - list.clientHeight + 8;
  }
  function step(by) {
    const index = shown.findIndex(clip => clip.id === state.chosen) + by;
    if (shown[index]) choose(shown[index].id);
  }

  async function paste(clip) {
    if (!clip || clip.secret) return;
    const say = window.copyard.say;
    try {
      if (clip.kind === 'image') {
        const picture = Object.assign(new Image(), { src: 'media/dusk.webp' });
        await picture.decode();
        const canvas = Object.assign(document.createElement('canvas'), { width: picture.width, height: picture.height });
        canvas.getContext('2d').drawImage(picture, 0, 0);
        const blob = await new Promise(done => canvas.toBlob(done));
        await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
      } else {
        await navigator.clipboard.writeText(clip.text);
      }
      say(parts(clip)[0], 'Now on your clipboard');
    } catch {
      say('Your browser does not allow that', 'In the app, one click pastes it');
    }
  }

  root.addEventListener('click', event => {
    root.classList.add('used');
    const target = event.target.closest('button, .clip');
    if (!target) return;
    const { tab, place, file, clip } = target.dataset;
    if (tab) state.tab = tab;
    if (place) state.place = place === state.place ? 'latest' : place;
    if (tab || place) draw({ keep: false });
    if (file) {
      const moved = clips[file];
      moved.folder = moved.suggest;
      delete moved.suggest;
      draw();
      at(`#clip-${file} .in`)?.classList.add('fresh');
      at(`.spot.${moved.folder}`)?.classList.add('fresh');
    }
    if (clip) { choose(+clip); list.focus({ preventScroll: true }); }
    const chosen = clips[state.chosen];
    switch (target.dataset.do) {
      case 'paste': paste(chosen); break;
      case 'pin': chosen.pinned = !chosen.pinned; draw(); at('[data-do="pin"]').focus({ preventScroll: true }); break;
      case 'clear': search(''); input.focus({ preventScroll: true }); break;
    }
  });
  root.addEventListener('dblclick', event => {
    const row = event.target.closest('.clip');
    if (row) paste(clips[row.dataset.clip]);
  });
  root.addEventListener('focusin', () => root.classList.add('used'));
  root.addEventListener('keydown', event => {
    if (event.target !== input && event.target !== list) return;
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      step(event.key === 'ArrowDown' ? 1 : -1);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      paste(clips[state.chosen]);
    } else if (event.key === 'Escape' && state.words) {
      event.preventDefault();
      search('');
    }
  });

  function search(words) {
    state.words = words;
    if (input.value !== words) input.value = words;
    draw({ keep: false });
  }
  input.addEventListener('input', () => { stopTyping(); search(input.value); });

  /// Types words into the search, letter by letter.
  let typing;
  const stopTyping = () => clearInterval(typing);
  function type(words) {
    stopTyping();
    Object.assign(state, { tab: 'all', place: 'latest' });
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return search(words);
    let letters = 0;
    search('');
    typing = setInterval(() => {
      search(words.slice(0, letters += 1));
      if (letters === words.length) stopTyping();
    }, 55);
  }

  /// Puts something from this page on top of the list.
  function take(text, isCode) {
    text = text.trim();
    if (!text) return;
    const kind = /^https?:\/\/\S+$/i.test(text) ? 'link' : /^#([\da-f]{3}|[\da-f]{6})$/i.test(text) ? 'color'
      : /^[^\s@]+@[^\s@]+\.\w+$/.test(text) ? 'email' : isCode ? 'code' : 'text';
    // The same words again move up, as in the app.
    const before = clips.find(clip => clip.app === 'page' && clip.text === text);
    const clip = before || { id: clips.length, app: 'page', kind, text, ago: 0 };
    if (!before) clips.push(clip);
    clip.at = Date.now();
    if (before) order.splice(order.indexOf(clip), 1);
    order.unshift(clip);
    Object.assign(state, { tab: 'all', place: 'latest', chosen: clip.id });
    stopTyping();
    search('');
    at(`#clip-${clip.id}`)?.classList.add('fresh');
    return parts(clip)[0];
  }

  window.copyard = { ...window.copyard, take, type };
  draw();
  setInterval(() => { if (!document.hidden && !root.matches(':focus-within')) draw(); }, 60000);
})();
