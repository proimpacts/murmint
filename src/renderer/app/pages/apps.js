(function () {
  const { h } = UI;
  const api = window.murmint;
  const PRESETS = window.AppPresets || [];
  let editId = null;

  const STRENGTH = [
    { value: '', label: 'Default' },
    { value: '0', label: 'Verbatim' },
    { value: '1', label: 'Light' },
    { value: '2', label: 'Balanced' },
    { value: '3', label: 'Strong' },
  ];

  const ICONS = {
    discord: 'discord.svg', slack: 'slack.svg', teams: 'teams.svg', outlook: 'outlook.svg', gmail: 'gmail.png',
    'ai-chat': 'claude.svg', vscode: 'vscode.svg', cursor: 'cursor.svg', windsurf: 'windsurf.svg', jetbrains: 'jetbrains.svg', visualstudio: 'visualstudio.svg',
    terminal: 'terminal.svg', word: 'word.svg', notion: 'notion.svg', notepad: 'notepad.svg', browser: 'chrome.svg',
  };

  window.APP_ICONS = ICONS; // Home uses the same icons for its recent list

  const appIcon = (p) => h('span', { class: 'app-ico' },
    p.icon ? h('img', { src: p.icon, alt: '' })
      : ICONS[p.id] ? h('img', { src: `../assets/apps/${ICONS[p.id]}`, alt: '' })
        : window.icon('apps'));

  const overrideOf = (id) => App.cfg().appOverrides?.[id] || {};
  const styleName = (cfg, id) => cfg.styles.find((s) => s.id === id)?.name || 'Natural';

  // must match the engine's norm_proc
  const normProgram = (p) => String(p).trim().toLowerCase().split(/[\\/]/).pop().replace(/\.exe$/, '');
  const byName = (a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' });

  // mirrors is_added in profiles.rs
  const isAdded = (p) => {
    const ov = overrideOf(p.id);
    return p.custom === true || ov.added === true || !!ov.style || typeof ov.intensity === 'number' || !!ov.instruction || !!ov.rules?.length;
  };

  const fallbackStyle = (cfg, p) => styleName(cfg, p.style || cfg.formatting.style);

  const setOverride = (id, key, value, render) =>
    App.set(`appOverrides.${id}.${key}`, value, render ? { render: true } : undefined);

  function summary(cfg, p) {
    const ov = overrideOf(p.id);
    if (ov.enabled === false) return 'Off. This app uses your default writing style.';
    const bits = [`${ov.style && cfg.styles.some((x) => x.id === ov.style) ? styleName(cfg, ov.style) : fallbackStyle(cfg, p)} style`];
    if (typeof ov.intensity === 'number') bits.push(STRENGTH[ov.intensity + 1].label.toLowerCase());
    if (ov.instruction) bits.push(ov.overrideRules ? 'only your notes' : 'your notes');
    const rules = (ov.rules || []).filter((r) => r.enabled !== false && r.text?.trim()).length;
    if (rules) bits.push(rules === 1 ? '1 rule' : `${rules} rules`);
    return bits.join(', ');
  }

  // One app, like a provider on the Models page: a row with its switch, which opens to show the app's settings.
  function appRow(cfg, p) {
    const ov = overrideOf(p.id);
    const off = ov.enabled === false;
    const open = editId === p.id;
    const styleOptions = [
      { value: '', label: `Default (${fallbackStyle(cfg, p)})` },
      ...cfg.styles.map((s) => ({ value: s.id, label: s.name })),
    ];
    const toggle = UI.toggle(!off, (v) => setOverride(p.id, 'enabled', v, true), `${p.name} settings`);
    const row = h('div', { class: `mline${open ? ' open' : ''}`, role: 'button', tabindex: 0, 'aria-expanded': String(open) },
      appIcon(p),
      h('div', { class: 'grow' }, h('b', null, p.name), h('span', null, summary(cfg, p))),
      toggle,
      h('span', { class: 'chev' }, window.icon('chevron')));
    const flip = () => { editId = open ? null : p.id; App.render(); };
    row.addEventListener('click', (e) => { if (!toggle.contains(e.target)) flip(); });
    row.addEventListener('keydown', (e) => { if (e.key === 'Enter' && e.target === row) flip(); });
    if (!open) return [row];

    const saveNotes = UI.debounce((v) => setOverride(p.id, 'instruction', v));
    const programs = (p.process || []).join(', ') || 'anything with a matching window title';
    const panel = h('div', { class: 'mmenu app-menu' },
      UI.row('Writing style', 'How Murmint writes in this app.',
        UI.select(styleOptions, ov.style && cfg.styles.some((x) => x.id === ov.style) ? ov.style : '', (v) => setOverride(p.id, 'style', v, true), 'w-md')),
      UI.row('Strength', 'How much gets rewritten in this app. Default follows Writing.',
        UI.select(STRENGTH, typeof ov.intensity === 'number' ? String(ov.intensity) : '',
          (v) => setOverride(p.id, 'intensity', v === '' ? null : Number(v), true), 'w-md')),
      h('div', { class: 'row stack' },
        h('div', null, h('div', { class: 't' }, 'Notes'), h('div', { class: 'd' }, 'Murmint is told these every time it writes here. Leave empty to keep the built-in note.')),
        UI.textarea({ value: ov.instruction || '', placeholder: p.instruction || 'e.g. Keep it short. No sign-off.', rows: 3, onInput: (v) => saveNotes(v) })),
      h('div', { class: 'row stack' },
        h('div', null, h('div', { class: 't' }, 'Rules'), h('div', { class: 'd' }, 'Followed here on top of your rules from Writing.')),
        window.ruleEditor(`app-${p.id}`, () => overrideOf(p.id).rules || [], (list, render) => setOverride(p.id, 'rules', list, render))),
      UI.row('Only use these notes and rules', 'Turn on to leave out your rules from Writing in this app, so only the notes and rules above apply.',
        UI.toggle(ov.overrideRules === true, (v) => setOverride(p.id, 'overrideRules', v), `${p.name} notes only`)),
      h('div', { class: 'mmenu-foot' },
        h('span', { class: 'muted' }, `Matches: ${programs}`), h('span', { class: 'grow' }),
        UI.btn('Reset to default', { variant: 'ghost sm', onClick: () => { App.set(`appOverrides.${p.id}`, p.custom ? {} : { added: true }, { render: true }); } }),
        UI.btn('Remove from list', { variant: 'ghost danger sm', onClick: async () => {
          if (!(await UI.confirm(`Remove ${p.name}? Murmint goes back to your default style there.`, 'Remove'))) return;
          editId = null;
          if (p.custom) App.set('appProfiles', App.cfg().appProfiles.filter((x) => x.id !== p.id));
          App.set(`appOverrides.${p.id}`, {}, { render: true });
        } })));
    return [row, panel];
  }

  // the groups of the app list, in order; browsers are told apart from other "auto" apps by id
  const BROWSERS = new Set(['chrome', 'edge', 'firefox', 'brave', 'opera', 'vivaldi', 'arc']);
  const GROUPS = [['chat', 'Chat'], ['email', 'Email'], ['ai', 'AI apps'], ['browser', 'Browsers'], ['code', 'Code'], ['notes', 'Notes and documents'], ['other', 'Other']];
  const groupOf = (kind, id) => kind === 'chat' ? 'chat' : kind === 'email' ? 'email' : kind === 'prompt' ? 'ai' : kind === 'code' ? 'code'
    : kind === 'document' || id === 'notepad' ? 'notes' : BROWSERS.has(id) ? 'browser' : 'other';

  // Murmint's own list of apps, grouped; the ones already added are left out. Anything else goes through "Add an app".
  function addAppModal() {
    const cfg = App.cfg();
    const profiles = cfg.appProfiles || [];
    const procsOf = (p) => (p.process || []).map(normProgram);
    const addedProcs = new Set(profiles.filter(isAdded).flatMap(procsOf));

    const entries = [];
    for (const pr of PRESETS) {
      const builtin = pr.builtin && profiles.find((p) => p.id === pr.builtin);
      const done = builtin ? isAdded(builtin) : pr.process.some((q) => addedProcs.has(normProgram(q)));
      if (!done) entries.push({ key: `preset:${pr.id}`, group: groupOf(pr.kind, pr.id), name: pr.name, icon: `../assets/apps/${pr.icon}`, process: pr.process, kind: pr.kind, style: pr.style, builtin });
    }
    // matched by the window title, in a browser
    for (const p of profiles) {
      if (!p.custom && !(p.process || []).length && !isAdded(p)) entries.push({ key: `web:${p.id}`, group: groupOf(p.kind, p.id), name: p.name, icon: ICONS[p.id] ? `../assets/apps/${ICONS[p.id]}` : null, builtin: p });
    }

    let chosen = null, style = '', filter = '';
    const items = new Map();
    const list = h('div', { class: 'apick' });
    const select = (key) => { chosen = key; items.forEach((el, k) => el.classList.toggle('on', k === key)); };
    const paint = () => {
      items.clear();
      const groups = GROUPS.map(([id, title]) => [title, entries.filter((e) => e.group === id && (!filter || e.name.toLowerCase().includes(filter))).sort(byName)]).filter(([, rows]) => rows.length);
      list.replaceChildren(...groups.flatMap(([title, rows]) => [
        h('div', { class: 'apick-head' }, title),
        h('div', { class: 'apick-grid' }, ...rows.map((e) => {
          const el = h('button', { type: 'button', class: `apick-item${e.key === chosen ? ' on' : ''}`, on: { click: () => select(e.key), dblclick: () => { select(e.key); createFromList(); } } },
            appIcon({ ...(e.builtin || {}), icon: e.icon }), h('span', { class: 'apick-name' }, e.name), h('span', { class: 'apick-tick' }, window.icon('check')));
          items.set(e.key, el);
          return el;
        })),
      ]));
      if (!groups.length) list.append(h('div', { class: 'apick-none' }, filter ? 'Nothing on the list matches that. Use "Add an app" below for anything else.' : 'Every app on the list is already added.'));
    };

    const styleSelect = () => UI.select(
      [{ value: '', label: 'Usual for this app' }, ...cfg.styles.map((x) => ({ value: x.id, label: x.name }))],
      style, (v) => { style = v; }, 'w-md');
    let close;
    const finish = (id) => { editId = id; close(); App.render(); };
    const addProfile = (name, process, icon, kind = 'auto', defStyle = '') => {
      const profile = { id: 'app-' + UI.uid().slice(0, 8), name, process, title: [], kind, style: style || defStyle, intensity: null, instruction: '', custom: true, ...(icon ? { icon } : {}) };
      App.set('appProfiles', [...App.cfg().appProfiles, profile]);
      finish(profile.id);
    };

    function createFromList() {
      const e = entries.find((x) => x.key === chosen);
      if (!e) { UI.toast('Pick an app first', 'error'); return; }
      if (e.builtin) {
        App.set(`appOverrides.${e.builtin.id}`, { added: true, ...(style ? { style } : {}) });
        finish(e.builtin.id);
        return;
      }
      addProfile(e.name, e.process, e.icon, e.kind, e.style);
    }

    // any program: its .exe, or one that is running now
    function anyApp() {
      let icon = null;
      const name = UI.input({ placeholder: 'Name, e.g. My editor' });
      const program = UI.input({ placeholder: 'Program, e.g. myeditor', mono: true });
      const runningList = h('div', { class: 'apick apick-running' }, h('div', { class: 'apick-none' }, UI.loader('Loading'), ' Finding the programs that are open…'));
      const use = (a) => {
        name.value = a.name; program.value = a.process; icon = a.icon;
        runningList.querySelectorAll('.apick-item').forEach((el) => el.classList.toggle('on', el.dataset.process === a.process));
      };
      api.runningApps().then((found) => {
        if (!runningList.isConnected) return;
        const free = (found || []).filter((a) => !addedProcs.has(a.process));
        runningList.replaceChildren(free.length
          ? h('div', { class: 'apick-grid' }, ...free.map((a) => {
            const el = h('button', { type: 'button', class: 'apick-item', 'data-process': a.process, on: { click: () => use(a) } },
              appIcon({ icon: a.icon }), h('span', { class: 'apick-name' }, a.name), h('span', { class: 'apick-tick' }, window.icon('check')));
            return el;
          }))
          : h('div', { class: 'apick-none' }, 'No other programs are open. Choose its file instead.'));
      }).catch(() => runningList.replaceChildren(h('div', { class: 'apick-none' }, 'Couldn\'t list the open programs. Choose its file instead.')));
      const browse = async () => {
        const found = await api.pickProgram();
        if (!found) return;
        program.value = found.process;
        if (!name.value.trim()) name.value = found.name;
        icon = found.icon;
      };
      const create = () => {
        const label = name.value.trim();
        const proc = normProgram(program.value);
        if (!label || !proc) { UI.toast('Add a name and choose the program', 'error'); return; }
        const taken = profiles.find((p) => isAdded(p) && procsOf(p).includes(proc));
        if (taken) { UI.toast(`${taken.name} already covers that program.`, 'error'); return; }
        addProfile(label, [proc], icon);
      };
      wrap.replaceChildren(
        h('div', { class: 'apm-head' }, h('h3', null, 'Add an app'), h('p', null, 'Pick a program that is open now, or choose its .exe file.')),
        h('div', { class: 'apm-body' },
          h('div', { class: 'apm-label' }, 'Open now'), runningList,
          h('div', { class: 'apm-label' }, 'Or choose the program'),
          h('div', { class: 'flex' }, program, UI.btn('Choose .exe…', { variant: 'sm', onClick: browse })),
          h('div', { class: 'apm-label' }, 'Name'), name,
          h('div', { class: 'apm-label' }, 'Writing style'), styleSelect()),
        h('div', { class: 'apm-foot' }, h('span', { class: 'grow' }),
          UI.btn('Back', { variant: 'ghost sm', onClick: showList }),
          UI.btn('Add', { variant: 'primary sm', onClick: create })));
    }

    function showList() {
      style = '';
      const search = UI.input({ placeholder: 'Search apps', value: filter, onInput: (v) => { filter = v.trim().toLowerCase(); paint(); } });
      wrap.replaceChildren(
        h('div', { class: 'apm-head' }, h('h3', null, 'Add an app'), h('p', null, 'Pick an app, then choose how Murmint writes in it.')),
        h('div', { class: 'apm-body' }, search, list,
          h('div', { class: 'apm-row' }, h('span', { class: 'apm-label' }, 'Writing style'), styleSelect())),
        h('div', { class: 'apm-foot' },
          h('button', { type: 'button', class: 'apm-link', on: { click: anyApp } }, window.icon('plus'), 'Add an app'),
          h('span', { class: 'grow' }),
          UI.btn('Cancel', { variant: 'ghost sm', onClick: () => close() }),
          UI.btn('Add', { variant: 'primary sm', onClick: createFromList })));
      paint();
      setTimeout(() => search.focus(), 40);
    }

    const wrap = h('div', { class: 'appmodal' });
    close = UI.modal(wrap);
    showList();
  }

  Pages.apps = {
    render(root, App) {
      const cfg = App.cfg();
      const added = (cfg.appProfiles || []).filter(isAdded);
      root.append(UI.pageHead('Apps', 'A writing style for each app.'));
      root.append(h('section', { class: 'section svc' },
        h('div', { class: 'sec-row' },
          h('div', null, h('h2', null, 'Your apps', added.length ? UI.badge(String(added.length)) : ''),
            h('p', { class: 'desc' }, `Add the apps you want to treat differently. Everything else uses your default style, ${styleName(cfg, cfg.formatting.style)}, which you set under Writing.`)),
          h('div', { class: 'svc-acts' }, UI.btn('Add', { icon: 'plus', variant: 'sm primary', onClick: addAppModal }))),
        h('div', { class: 'card flush' }, added.length
          ? h('div', { class: 'mlist2' }, ...added.flatMap((p) => appRow(cfg, p)))
          : h('div', { class: 'svc-empty' }, 'No apps yet. Press Add, pick one of your apps, and give it its own writing style.'))));
    },
  };
})();
