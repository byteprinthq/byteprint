// This file runs in the panel as it is: no build. h('p', {}, 'text') is what <p>text</p> becomes.
import { createElement as h, useEffect, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Alert, Button, Card, Input, NamedIcon, PageContentBlock, PanelLink, SLOT_NAMES, Spinner, Switch, fromNow, http, httpErrorToHuman, toast } from '@pterodactyl/sdk';
import { copy, showPlaces, showsPlaces } from './places.js';
import parts from './parts.js';

const ask = (key, address) => ({ queryKey: ['byteprint', key], queryFn: () => http.get(address).then((answer) => answer.data) });

function Mark() {
    const square = (x, y, piece) => h('rect', { key: `${x}${y}`, x, y, width: 26, height: 26, rx: 5, className: piece ? 'byp-mark-piece' : 'byp-mark-square' });

    return h('svg', { viewBox: '0 0 65 67', className: 'byp-mark', 'aria-hidden': true }, square(0, 10), square(0, 39), square(29, 39), square(37, 2, true));
}

const Dot = ({ tone }) => h('span', { className: `byp-dot byp-dot-${tone}`, 'aria-hidden': true });

// The panel's own card, so every theme draws it the way it draws all others.
const Section = ({ title, note, children }) => h(Card, { title }, h('div', { className: 'byp-section' }, note && h('p', { className: 'byp-soft' }, note), children));

/** A page of the panel. Pages of extensions are part of Byteprint, so they open from here. */
const Open = ({ path, className = 'byp-quiet', children, ...rest }) => h(PanelLink, { destination: { to: `/panel/${path}` }, className, ...rest }, children);

function Command({ text, about }) {
    return h('div', { className: 'byp-command' },
        h('div', {}, h('code', {}, text), about && h('p', {}, about)),
        h('button', { type: 'button', className: 'byp-quiet', onClick: () => copy(text), 'aria-label': `Copy ${text}` }, 'Copy'),
    );
}

const Row = ({ tone, icon, name, version, text, children }) => h('li', { className: 'byp-row' },
    icon && h(NamedIcon, { name: icon, size: 22, className: 'byp-icon', 'aria-hidden': true }),
    h(Dot, { tone }),
    h('div', { className: 'byp-row-text' }, h('p', {}, h('strong', {}, name), version && h('span', {}, version)), text && h('p', { className: 'byp-soft' }, text)),
    children && h('div', { className: 'byp-row-end' }, children),
);

const Fact = ({ label, value, tone }) => h('div', { className: 'byp-fact' }, h('dt', {}, label), h('dd', {}, tone && h(Dot, { tone }), value));

/** Asks before it does something for everyone. */
function useAction(refresh) {
    const [busy, setBusy] = useState(null);
    const run = async (key, address, done) => {
        setBusy(key);
        try {
            await http.post(address);
            toast.success(done);
        } catch (error) {
            toast.error(httpErrorToHuman(error));
        }
        await refresh();
        setBusy(null);
    };

    return [busy, run];
}

/** The way to the studio of the theme, when it has one. */
function Design({ studio, theme }) {
    return h(Section, { title: 'Design this panel' },
        h('div', { className: 'byp-command' },
            h('p', { className: 'byp-soft' }, `${studio.label} shows the real panel. Press any part of it and change it, for computers and phones. Only you see it until you save.`),
            h(Open, { path: studio.path, className: 'byp-main', 'aria-label': `Open ${studio.label}, the studio of ${theme.name}` }, `Open ${studio.label}`)),
    );
}

function Overview({ notes, extensions, themes, studio, open }) {
    const others = extensions.filter((e) => e.id !== 'byteprint');
    const broken = others.filter((e) => e.error);
    const theme = themes.find((t) => t.active);
    const doctor = notes.doctor;
    const last = notes.state?.points?.[0];
    const healthy = broken.length === 0 && !theme?.problem;

    return h('div', { className: 'byp-stack' },
        studio && h(Design, { studio, theme }),
        h(Section, { title: healthy ? 'Everything is running' : 'Something needs you' },
            h('dl', { className: 'byp-facts' },
                h(Fact, { label: 'Panel', value: notes.panel }),
                h(Fact, { label: 'Extensions', value: `${others.filter((e) => e.enabled).length} on, ${others.filter((e) => !e.enabled).length} off`, tone: broken.length ? 'bad' : 'good' }),
                h(Fact, { label: 'Theme', value: theme?.name ?? 'Classic', tone: theme?.problem ? 'bad' : 'good' }),
                h(Fact, { label: doctor ? `Checked ${fromNow(new Date(doctor.time * 1000))}` : 'Last check', value: doctor ? (doctor.fixes.length ? `${doctor.fixes.length} to fix` : 'Nothing to fix') : 'Not yet', tone: doctor ? (doctor.fixes.length ? 'care' : 'good') : 'off' }),
            ),
            broken.length > 0 && h('ul', { className: 'byp-list' }, broken.map((e) => h(Row, { key: e.id, tone: 'bad', name: e.name, version: e.version, text: e.error }))),
            doctor?.fixes.map((fix) => h(Command, { key: fix.command + fix.reason, text: fix.command, about: fix.reason })),
            !doctor && h(Command, { text: 'sudo byp doctor', about: 'Looks at the panel, its files and every extension. The result shows up here.' }),
        ),
        last && h(Section, { title: 'Last change' }, h('ul', { className: 'byp-list' }, h(Point, { point: last })), h('button', { type: 'button', className: 'byp-link', onClick: () => open('History') }, 'All changes')),
        h(Section, { title: 'Build for this panel', note: 'A theme can rebuild every page. An extension can add to all of them.' },
            h('button', { type: 'button', className: 'byp-link', onClick: () => open('Build') }, 'Start building'),
        ),
    );
}

function Extensions({ extensions, notes, refresh }) {
    const [busy, run] = useAction(refresh);
    const shown = extensions.filter((e) => e.id !== 'byteprint');

    return h('div', { className: 'byp-stack' },
        h(Section, { title: 'Installed', note: 'After a switch, reload the page to see the difference.' },
            shown.length === 0
                ? h('p', { className: 'byp-soft' }, 'Nothing yet. Add the first one with the command below.')
                : h('ul', { className: 'byp-list' }, shown.map((e) => h(Row, {
                    key: e.id, icon: e.icon || 'puzzle', name: e.name, version: e.version, text: e.error ?? e.description, tone: e.error ? 'bad' : e.enabled ? 'good' : 'off',
                }, e.enabled && notes.pages?.[e.id]?.map((page, _, all) => h(Open, { key: page.path, path: page.path, 'aria-label': `Open ${page.label}` }, all.length > 1 ? page.label : 'Open')), e.state !== 'invalid' && h(Switch, {
                    checked: e.enabled, disabled: busy !== null, 'aria-label': `${e.name} on`,
                    onChange: (on) => run(e.id, `/api/admin/extensions/${e.id}/${on ? 'enable' : 'disable'}`, `${e.name} is ${on ? 'on' : 'off'}.`),
                })))),
        ),
        h(Section, { title: 'Add, update, remove', note: 'On the machine of the panel. byp checks first, and goes back by itself when something breaks.' },
            h(Command, { text: 'sudo byp install my-extension.byp' }),
            h(Command, { text: 'sudo byp update' }),
            h(Command, { text: 'sudo byp remove my-extension' }),
        ),
        h(Section, { title: 'Settings and files' },
            h('div', { className: 'byp-command' }, h('p', { className: 'byp-soft' }, 'What an extension lets you set, and bringing one from your computer.'), h(Open, { path: 'extensions' }, 'Open'))),
    );
}

function Themes({ themes, preview, studio, refresh }) {
    const [busy, run] = useAction(refresh);
    const stop = () => http.delete('/api/admin/themes/preview').then(() => location.reload(), (error) => toast.error(httpErrorToHuman(error)));

    return h('div', { className: 'byp-stack' },
        preview && h(Section, {
            title: 'You see a preview',
            note: `Only you see ${themes.find((t) => t.id === preview)?.name ?? preview}. Everyone else sees the theme that is in use.`,
        }, h('div', {}, h(Button, { size: 'small', onClick: stop }, 'Stop preview'))),
        h(Section, { title: 'Themes', note: 'The one you choose is shown to everyone who uses this panel.' },
            h('ul', { className: 'byp-list' }, themes.map((t) => h(Row, {
                key: t.id, icon: t.icon || 'palette', name: t.name, version: t.version, text: t.problem ?? t.description, tone: t.problem ? 'bad' : t.active ? 'good' : 'off',
            }, t.active
                ? h('span', { className: 'byp-row-end' }, h('span', { className: 'byp-soft' }, 'In use'), studio && h(Open, { path: studio.path }, studio.label))
                : h(Button, { size: 'small', color: 'grey', disabled: busy !== null || !!t.problem, isLoading: busy === t.id, onClick: async () => {
                    await run(t.id, `/api/admin/themes/${t.id}/activate`, `${t.name} is in use. Reload to see it.`);
                } }, 'Use')))),
        ),
        h(Section, { title: 'Add a theme' }, h(Command, { text: 'sudo byp theme my-look.byp', about: 'Installs it and shows it in one step.' }), h(Command, { text: 'sudo byp theme classic', about: "Back to the panel's own look." })),
        h(Section, { title: 'Settings and trying out' },
            h('div', { className: 'byp-command' }, h('p', { className: 'byp-soft' }, 'The settings of every theme, and seeing one before anybody else does.'), h(Open, { path: 'themes' }, 'Open'))),
    );
}

const results = { done: ['good', 'Done'], failed: ['bad', 'Did not work, put back'], undone: ['off', 'Undone'], unfinished: ['bad', 'Cut off half way'], kept: ['off', 'A copy to go back to'] };

function Point({ point }) {
    const [tone, word] = results[point.result] ?? ['off', point.result];
    const changes = point.changes.map((c) => `${c.id} ${c.before && c.after && c.before !== c.after ? `${c.before} to ${c.after}` : c.after ?? 'removed'}`).join(', ');

    return h(Row, { tone, name: `byp ${point.command}`, text: [word, changes, point.database && 'database copy kept'].filter(Boolean).join('. ') },
        h('time', { className: 'byp-soft', dateTime: new Date(point.time * 1000).toISOString() }, fromNow(new Date(point.time * 1000))));
}

function History({ notes }) {
    const points = notes.state?.points ?? [];

    return h('div', { className: 'byp-stack' },
        h(Section, { title: 'What byp changed', note: 'Switches used on this page or on the pages of the panel are in the activity log of the panel.' },
            points.length ? h('ul', { className: 'byp-list' }, points.map((p) => h(Point, { key: p.number, point: p }))) : h('p', { className: 'byp-soft' }, 'Nothing yet.')),
        h(Section, { title: 'Go back' },
            h(Command, { text: 'sudo byp undo', about: 'The last change, whatever it was.' }),
            h(Command, { text: 'sudo byp off --all', about: 'In an emergency: every extension off. Settings and data stay.' })),
    );
}

const kinds = { layout: 'Frame', page: 'Page', block: 'Piece' };

function Finder({ title, note, label, items }) {
    const [word, setWord] = useState('');
    const [all, setAll] = useState(false);
    const found = items.filter((i) => `${i.name} ${i.text ?? ''}`.toLowerCase().includes(word.trim().toLowerCase()));
    const shown = all ? found : found.slice(0, 8);

    return h(Section, { title, note },
        h(Input, { type: 'search', value: word, placeholder: 'Search', 'aria-label': label, onChange: (e) => setWord(e.target.value) }),
        h('ul', { className: 'byp-list byp-names' }, shown.map((i) => h('li', { key: i.name },
            h('button', { type: 'button', onClick: () => copy(i.copy), title: i.copy }, h('code', {}, i.name), i.text && h('span', {}, i.text))))),
        found.length === 0 && h('p', { className: 'byp-soft' }, 'No name with that word.'),
        found.length > 8 && h('button', { type: 'button', className: 'byp-link', onClick: () => setAll(!all) }, all ? 'Show fewer' : `Show all ${found.length}`),
    );
}

function Build() {
    const [on] = useState(showsPlaces);

    return h('div', { className: 'byp-stack' },
        h(Section, { title: 'Start', note: 'On your own machine, not on the one people use.' },
            h(Command, { text: 'byp lab', about: 'A practice panel on your machine. Needs Docker.' }),
            h(Command, { text: 'byp init my-extension', about: 'An extension that is written as conf.yml.' }),
            h(Command, { text: 'byp convert my-extension.blueprint', about: 'Bring an extension for v1 over.' }),
            h(Command, { text: 'byp create my-panel --template layout', about: 'A theme that rebuilds the whole panel, in React.' }),
            h(Command, { text: 'byp dev --lab', about: 'In its folder. Every save is checked, built and shown.' }),
            h(Command, { text: 'byp package', about: 'One file to share.' })),
        h(Section, { title: 'See the places on the pages', note: 'Marks every place an extension can use, right where it is. Only in this browser. Click a name to copy its line.' },
            h(Switch, { checked: on, onChange: showPlaces, label: 'Show places' })),
        h(Finder, {
            title: `${SLOT_NAMES.length} places for extensions`, note: 'Click one to copy the line that adds something there.', label: 'Search places',
            items: SLOT_NAMES.map((name) => ({ name, copy: `slots.register('${name}', Component);` })),
        }),
        h(Finder, {
            title: `${parts.length} parts a theme can rebuild`, note: 'Click one to copy the command that gives you its source.', label: 'Search parts',
            items: parts.map((p) => ({ name: p.name, text: `${kinds[p.kind] ?? p.kind}. ${p.about}`, copy: `byp take ${p.name}` })),
        }),
    );
}

const tabs = { Overview, Extensions, Themes, History, Build };
const fromAddress = () => Object.keys(tabs).find((name) => `#${name.toLowerCase()}` === location.hash) ?? 'Overview';

export default function Page() {
    const [tab, setTab] = useState(fromAddress);
    useEffect(() => {
        const follow = () => setTab(fromAddress());
        addEventListener('hashchange', follow);

        return () => removeEventListener('hashchange', follow);
    }, []);
    const notes = useQuery(ask('notes', '/api/admin/extensions/byteprint/notes'));
    const extensions = useQuery(ask('extensions', '/api/admin/extensions'));
    const themes = useQuery(ask('themes', '/api/admin/themes'));
    const all = [notes, extensions, themes];
    const error = all.find((q) => q.error)?.error;
    // On a phone the row of tabs is wider than the screen.
    // The braces matter: newer browsers answer with a promise, which React would take for a clean-up.
    useEffect(() => {
        document.getElementById(`byp-tab-${tab}`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    }, [tab]);
    const refresh = () => Promise.all(all.map((q) => q.refetch()));
    const open = (name) => {
        setTab(name);
        history.replaceState(history.state, '', `#${name.toLowerCase()}`);
    };
    const move = (event) => {
        const names = Object.keys(tabs);
        const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
        if (!step) return;
        const next = names[(names.indexOf(tab) + step + names.length) % names.length];
        open(next);
        document.getElementById(`byp-tab-${next}`)?.focus();
    };
    const themeIds = new Set((themes.data?.data ?? []).map((t) => (t.attributes ?? t).id));
    const active = (themes.data?.data ?? []).map((t) => t.attributes ?? t).find((t) => t.active);
    const data = {
        notes: notes.data,
        // A theme with a page of its own under Admin: that is where it is designed.
        studio: active && notes.data?.pages?.[active.id]?.[0],
        extensions: (extensions.data?.data ?? []).filter((e) => !themeIds.has(e.id)),
        themes: (themes.data?.data ?? []).map((t) => t.attributes ?? t),
        preview: themes.data?.meta?.preview,
        refresh,
        open,
    };

    return h(PageContentBlock, { title: 'Byteprint' },
        h('div', { className: 'byp-page' },
            h('header', { className: 'byp-head' }, h(Mark), h('div', {}, h('h1', {}, 'Byteprint', notes.data?.state?.byp && h('span', {}, notes.data.state.byp)), h('p', {}, 'by Zrzur'))),
            h('div', { className: 'byp-tabs', role: 'tablist', 'aria-label': 'Byteprint', onKeyDown: move }, Object.keys(tabs).map((name) => h('button', {
                key: name, id: `byp-tab-${name}`, type: 'button', role: 'tab', 'aria-selected': tab === name, 'aria-controls': 'byp-panel', tabIndex: tab === name ? 0 : -1, onClick: () => open(name),
            }, name)), data.studio && h(Open, { path: data.studio.path, className: 'byp-tab-out' }, data.studio.label)),
            h('div', { id: 'byp-panel', role: 'tabpanel', 'aria-labelledby': `byp-tab-${tab}` },
                error ? h(Alert, { type: 'danger' }, httpErrorToHuman(error)) : all.some((q) => q.isPending) ? h(Spinner, { centered: true }) : h(tabs[tab], data)),
        ),
    );
}
