// The overview: what needs somebody, a search, and every extension by its purpose.
import { createElement as h, useState } from 'react';
import { Input } from '@pterodactyl/sdk';
import { byPurpose } from './known.js';
import { Dot, Face, Fact, Go, Icon, Open } from './ui.js';
import { Needs, stateOf } from './trouble.js';
import { aboutOf, ago, nameOf, t } from './words.js';

// Kept while the page is open, so that the way back from an extension leads to the same words.
let last = '';

/** Where it is set up: a page of its own, or the form the panel shows. */
export const settingsOf = (one, notes) => notes.pages?.[one.id] ?? [];

function Tile({ one, notes, fresh }) {
    const [tone, state] = stateOf(one, notes);
    const name = nameOf(one);
    const form = one.enabled && notes.forms?.includes(one.id);
    const word = t(state === 'stateWaits' ? 'setUp' : 'settings');
    // The dot stays beside the last word when a long name takes two lines.
    const [last, ...rest] = name.split(' ').reverse();
    const words = rest.length ? [rest.reverse().join(' ')] : [];
    const [page] = one.enabled ? settingsOf(one, notes) : [];

    return h('li', { className: `byp-tile${one.enabled ? '' : ' byp-tile-off'}` },
        h(Face, { id: one.id, icon: one.icon }),
        h('div', { className: 'byp-tile-text' },
            h('h3', {}, h(Go, { to: { extension: one.id }, className: 'byp-tile-name' }, ...words, words.length > 0 && ' ', h('span', { className: 'byp-last' }, last, h(Dot, { tone, label: t(state) }))), fresh && h('span', { className: 'byp-soft' }, t('newer', { version: fresh.version }))),
            h('p', { className: 'byp-soft' }, aboutOf(one))),
        page ? h(Open, { path: page.path, className: 'byp-quiet byp-tile-set', 'aria-label': `${name}: ${word}` }, word)
            : form && h(Go, { to: { extension: one.id, part: 'settings' }, className: 'byp-quiet byp-tile-set', 'aria-label': `${name}: ${word}` }, word));
}

export function Search({ value, onChange, label }) {
    return h('div', { className: 'byp-search' }, h(Icon, { name: 'search', size: 20 }),
        h(Input, { type: 'search', value, placeholder: label, 'aria-label': label, autoComplete: 'off', onChange: (event) => onChange(event.target.value) }));
}

export const matches = (one, words) => {
    const text = `${one.id} ${one.name} ${nameOf(one)} ${one.description ?? ''} ${aboutOf(one)} ${(one.keywords ?? []).join(' ')}`.toLocaleLowerCase();

    return words.toLocaleLowerCase().split(/\s+/).every((word) => text.includes(word));
};

export default function Home(data) {
    const { notes, extensions, themes, updates } = data;
    const [words, setWords] = useState(last);
    const search = (value) => setWords((last = value));
    const all = [...extensions, ...themes.filter((one) => one.id !== 'classic').map((one) => ({ ...one, enabled: one.active, error: null }))].filter((one) => one.state !== 'invalid');
    const found = all.filter((one) => matches(one, words.trim()));
    const theme = themes.find((one) => one.active);
    const doctor = notes.doctor;

    return h('div', { className: 'byp-stack' },
        h(Search, { value: words, onChange: search, label: t('searchHere') }),
        words.trim() === '' && h(Needs, data),
        byPurpose(found).map(([group, some]) => h('section', { key: group, className: 'byp-group' }, h('h2', {}, t(`group_${group}`)),
            h('ul', { className: 'byp-tiles' }, some.map((one) => h(Tile, { key: one.id, one, notes, fresh: updates.find((other) => other.id === one.id) }))))),
        found.length === 0 && h('div', { className: 'byp-empty' }, h('p', {}, all.length === 0 ? t('none') : t('nothingFound')), h(Go, { to: { tab: 'more' }, className: 'byp-main' }, t('tab_more'))),
        h('dl', { className: 'byp-facts' },
            h(Fact, { label: t('panel') }, h('bdi', {}, notes.panel)),
            h(Fact, { label: t('extensions') }, t('onOff', { on: all.filter((one) => one.enabled).length, off: all.filter((one) => !one.enabled).length })),
            h(Fact, { label: t('theme') }, theme?.name ?? 'Classic'),
            h(Fact, { label: t('checked'), tone: doctor ? (doctor.fixes.length ? 'care' : 'good') : 'off' }, doctor ? ago(doctor.time) : t('notYet'))),
    );
}
