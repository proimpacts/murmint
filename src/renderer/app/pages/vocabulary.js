(function () {
  const { h } = UI;

  // How sure Murmint is about a heard form: its score fades by half every 30 days it isn't heard (as in the engine), and
  // it is corrected to the word once it reaches 1.8.
  const PROMOTE = 1.8;
  const faded = (h) => (h.score || 0) * 0.5 ** ((Date.now() - (h.last || Date.now())) / 86400000 / 30);
  const letters = (s) => String(s || '').toLowerCase().replace(/[^a-z0-9]/g, '');

  // One word: its spelling, and the ways Murmint hears it. A heard form you remove is never learned again.
  function editWord(v) {
    const all = App.cfg().personal.vocabulary;
    let sounds = [...(v.sounds || [])];
    let heard = [...(v.heard || [])];
    const blocked = new Set((v.notHeardAs || []).map((x) => x.toLowerCase()));
    const spelling = UI.input({ value: v.term });
    const list = h('div', { class: 'vedit-list' });
    const newForm = UI.input({ placeholder: 'Add a way it is heard, and press Enter' });

    const remove = (form) => {
      sounds = sounds.filter((x) => letters(x) !== letters(form));
      heard = heard.filter((x) => letters(x.as) !== letters(form));
      blocked.add(form.toLowerCase());
      draw();
    };
    const row = (form, note, sure) => h('div', { class: 'vedit-row' },
      h('div', { class: 'grow' }, h('div', { class: 't' }, form), h('div', { class: 'd' }, note)),
      sure != null ? h('div', { class: 'vedit-sure', title: `${Math.round(sure * 100)}% sure` }, h('i', { style: { width: `${Math.round(sure * 100)}%` } })) : '',
      UI.btn('', { icon: 'x', variant: 'ghost icon', title: `Remove ${form}`, onClick: () => remove(form) }));
    const draw = () => {
      const rows = sounds.map((form) => {
        const h1 = heard.find((x) => letters(x.as) === letters(form));
        if (h1 && h1.learned) return row(form, `Learned · heard ${h1.count || 1} time${h1.count === 1 ? '' : 's'}, last ${UI.ago(h1.last)}`, Math.min(1, faded(h1) / PROMOTE));
        return row(form, v.trained ? 'From voice training' : 'Added by you', null);
      });
      // heard, but not often enough yet to be corrected
      const learning = heard.filter((x) => !sounds.some((f) => letters(f) === letters(x.as)) && faded(x) >= 0.25);
      if (learning.length) {
        rows.push(h('div', { class: 'vedit-sub' }, 'Still learning'));
        rows.push(...learning.map((x) => row(x.as, `Heard ${x.count || 1} time${x.count === 1 ? '' : 's'}, last ${UI.ago(x.last)}. Not corrected yet.`, Math.min(1, faded(x) / PROMOTE))));
      }
      list.replaceChildren(...(rows.length ? rows : [h('div', { class: 'vedit-empty' }, 'Nothing yet. When Murmint hears this word written another way, it shows up here.')]));
    };
    newForm.addEventListener('keydown', (e) => {
      if (e.key !== 'Enter') return;
      const form = newForm.value.trim().toLowerCase().replace(/\s+/g, ' ');
      if (!form || letters(form) === letters(spelling.value) || sounds.some((x) => letters(x) === letters(form))) { newForm.value = ''; return; }
      sounds.push(form);
      blocked.delete(form);
      newForm.value = '';
      draw();
    });
    draw();

    const save = () => {
      const term = spelling.value.trim();
      if (!term) return;
      // a new spelling: the old one is corrected to it from now on
      if (letters(term) !== letters(v.term) && !sounds.some((x) => letters(x) === letters(v.term))) sounds.push(v.term.toLowerCase());
      const next = { ...v, term, sounds, heard, notHeardAs: [...blocked] };
      App.set('personal.vocabulary', all.map((x) => (x.id === v.id ? next : x)), { render: true });
      close();
    };
    const close = UI.modal(h('div', { class: 'vedit' },
      h('h3', null, v.term),
      h('p', { class: 'muted vedit-lead' }, 'The spelling Murmint types, and the ways it hears you say this word.'),
      h('label', { class: 'vedit-label' }, 'Spelling'), spelling,
      h('label', { class: 'vedit-label' }, 'Heard as'), list, newForm,
      h('div', { class: 'flex mt3' },
        UI.btn('Delete word', { variant: 'ghost', onClick: () => { App.set('personal.vocabulary', all.filter((x) => x.id !== v.id), { render: true }); close(); } }),
        h('span', { class: 'grow' }),
        UI.btn('Cancel', { variant: 'ghost', onClick: () => close() }),
        UI.btn('Save', { variant: 'primary', onClick: save }))));
  }

  // Vocabulary fills itself: Murmint notices unusual words in what you dictate, and once one has turned up in three
  // different sentences it is suggested here. Saying "add Kubernetes to my vocabulary" while dictating also works.
  function vocabulary(cfg) {
    const p = cfg.personal;
    const box = h('div');

    const add = (t) => {
      if (p.vocabulary.some((v) => v.term.toLowerCase() === t.toLowerCase())) return;
      const seen = { ...(p.vocabSeen || {}) };
      delete seen[t.toLowerCase()];
      App.set('personal.vocabSeen', seen);
      App.set('personal.vocabulary', [...p.vocabulary, { id: UI.uid(), term: t, sounds: [], note: 'suggested' }], { render: true });
    };
    const dismiss = (w) => {
      const seen = { ...(p.vocabSeen || {}) };
      delete seen[w.term.toLowerCase()];
      App.set('personal.vocabSeen', seen);
      App.set('personal.vocabDismissed', [...(p.vocabDismissed || []), w.term.toLowerCase()], { render: true });
    };

    const suggestions = Object.values(p.vocabSeen || {}).filter((w) => (w.count || 0) >= 3).sort((a, b) => b.count - a.count);
    if (suggestions.length) {
      box.append(h('div', { class: 'vpanel vsuggest' },
        h('div', { class: 'vpanel-head' }, h('h3', null, `Suggested words · ${suggestions.length}`),
          h('span', { class: 'muted', style: { fontSize: '11.5px' } }, 'Heard in several of your sentences')),
        ...suggestions.map((w) => h('div', { class: 'vrow' },
          h('div', { class: 'grow' }, h('div', { class: 't' }, w.term, h('span', { class: 'badge' }, `${w.count} sentences`)),
            h('div', { class: 'd', title: (w.sentences || []).join(' / ') }, (w.sentences || []).slice(-1)[0] || '')),
          UI.btn('Add', { icon: 'plus', variant: 'sm primary', onClick: () => add(w.term) }),
          UI.btn('', { icon: 'x', variant: 'ghost icon', title: 'Not a word to learn', onClick: () => dismiss(w) })))));
    }

    const list = h('div', { class: 'vpanel' },
      h('div', { class: 'vpanel-head' }, h('h3', null, p.vocabulary.length ? `Your words · ${p.vocabulary.length}` : 'Your words')));
    if (!p.vocabulary.length) {
      list.append(h('div', { class: 'vempty' }, 'No words yet. Just dictate: names and terms Murmint hears in several sentences show up here to add.'));
    } else {
      const chips = h('div', { class: 'chips' });
      for (const v of p.vocabulary) {
        const label = (v.note === 'suggested' || v.note === 'auto') ? 'Suggested' : v.note === 'voice' ? 'Said aloud' : '';
        const chip = UI.chip(v.term, () => App.set('personal.vocabulary', p.vocabulary.filter((x) => x.id !== v.id), { render: true }));
        if (label) chip.classList.add('learned');
        chip.title = [label, 'Click to see how Murmint hears it'].filter(Boolean).join(' · ');
        // how many ways it is heard, as a small number after the word
        if ((v.sounds || []).length) chip.insertBefore(h('span', { class: 'chip-n' }, String(v.sounds.length)), chip.lastChild);
        chip.classList.add('clickable');
        chip.addEventListener('click', (e) => { if (!e.target.closest('button')) editWord(v); });
        chips.append(chip);
      }
      list.append(chips);
    }
    box.append(list);
    return box;
  }

  Pages.vocabulary = {
    render(root, App) {
      root.append(UI.pageHead('Vocabulary', 'Names and words Murmint should always get right. It finds them as you dictate.'));
      root.append(vocabulary(App.cfg()));
    },
  };
})();
