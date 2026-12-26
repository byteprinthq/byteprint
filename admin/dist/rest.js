// Themes, what was changed, and what is needed to build.
import { createElement as h, useState } from 'react';
import { Input, SLOT_NAMES, Switch, http, httpErrorToHuman, toast } from '@pterodactyl/sdk';
import parts from './parts.js';
import { Box, Command, Dot, Face, Go, Open, useAction } from './ui.js';
import { copy } from './ui.js';
import { aboutOf, ago, has, nameOf, t } from './words.js';

export function Themes({ themes, preview, studio, refresh }) {
    const [busy, run] = useAction(refresh);
    const stop = () => http.delete('/api/admin/themes/preview').then(() => location.reload(), (error) => toast.error(httpErrorToHuman(error)));
    const active = themes.find((one) => one.active);

    return h('div', { className: 'byp-stack' },
        preview && h(Box, { title: t('previewOn') }, h('p', { className: 'byp-text' }, t('previewText', { name: themes.find((one) => one.id === preview)?.name ?? preview })), h('div', { className: 'byp-presses' }, h('button', { type: 'button', className: 'byp-main', onClick: stop }, t('previewStop')))),
        studio && h(Box, { title: t('design') }, h('p', { className: 'byp-text' }, t('designText', { name: studio.label })), h('div', { className: 'byp-presses' }, h(Open, { path: studio.path, className: 'byp-main', 'aria-label': `${t('open')}: ${studio.label}, ${active.name}` }, t('openName', { name: studio.label })))),
        h(Box, { title: t('tab_themes'), note: t('themesText') },
            h('ul', { className: 'byp-list' }, themes.map((one) => h('li', { key: one.id, className: 'byp-row' },
                h(Face, { id: one.id, icon: one.icon || 'palette', size: 36 }),
                h('div', { className: 'byp-row-text' }, h('p', {}, one.id === 'classic' ? h('strong', {}, one.name) : h(Go, { to: { extension: one.id }, className: 'byp-tile-name' }, nameOf(one)), h('bdi', { className: 'byp-soft' }, one.version), one.active && h(Dot, { tone: 'good', label: t('inUse') })),
                    h('p', { className: 'byp-soft' }, one.problem ?? (one.id === 'classic' ? t('classicText') : aboutOf(one)))),
                one.active ? h('span', { className: 'byp-soft' }, t('inUse')) : h('button', { type: 'button', className: 'byp-quiet', disabled: busy !== null || !!one.problem, onClick: () => run(one.id, `/api/admin/themes/${one.id}/activate`, t('themeUsed', { name: one.name })) }, t('use')))))),
        h(Box, { title: t('addTheme') }, h(Command, { text: 'sudo byp theme my-look.byp', about: t('addThemeText') }), h(Command, { text: 'sudo byp theme classic', about: t('classicBack') })),
        h(Box, { title: t('themeSettings') }, h('p', { className: 'byp-text' }, t('themeSettingsText')), h('div', { className: 'byp-presses' }, h(Open, { path: 'themes' }, t('open')))),
    );
}

const tones = { done: 'good', failed: 'bad', undone: 'off', unfinished: 'bad', kept: 'off' };

function Point({ point }) {
    const changes = point.changes.map((one) => `${one.id} ${one.before && one.after && one.before !== one.after ? `${one.before} > ${one.after}` : one.after ?? ''}`.trim());

    return h('li', { className: 'byp-row' }, h(Dot, { tone: tones[point.result] ?? 'off' }),
        h('div', { className: 'byp-row-text' }, h('p', {}, h('code', { dir: 'ltr' }, `byp ${point.command}`)),
            h('p', { className: 'byp-soft' }, h('span', {}, has(`result_${point.result}`) ? t(`result_${point.result}`) : point.result), changes.slice(0, 6).map((text, n) => h('bdi', { key: n }, text)), changes.length > 6 && h('span', {}, t('andMore', { count: changes.length - 6 })), point.database && h('span', {}, t('databaseKept')))),
        h('time', { className: 'byp-soft', dateTime: new Date(point.time * 1000).toISOString() }, ago(point.time)));
}

export function History({ notes }) {
    const points = notes.state?.points ?? [];

    return h('div', { className: 'byp-stack' },
        h(Box, { title: t('changed'), note: t('changedText') }, points.length ? h('ul', { className: 'byp-list' }, points.map((point) => h(Point, { key: point.number, point }))) : h('p', { className: 'byp-text' }, t('nothingYet'))),
        h(Box, { title: t('goBack') }, h(Command, { text: 'sudo byp undo', about: t('undoText') }), h(Command, { text: 'sudo byp off --all', about: t('emergency') })),
    );
}

function Finder({ title, note, label, items }) {
    const [word, setWord] = useState('');
    const [all, setAll] = useState(false);
    const found = items.filter((one) => `${one.name} ${one.text ?? ''}`.toLowerCase().includes(word.trim().toLowerCase()));

    return h(Box, { title, note },
        h(Input, { type: 'search', value: word, placeholder: t('search'), 'aria-label': label, onChange: (event) => setWord(event.target.value) }),
        h('ul', { className: 'byp-names', dir: 'ltr' }, (all ? found : found.slice(0, 8)).map((one) => h('li', { key: one.name },
            h('button', { type: 'button', onClick: () => copy(one.copy), title: one.copy }, h('code', {}, one.name), one.text && h('span', {}, one.text))))),
        found.length === 0 && h('p', { className: 'byp-soft' }, t('nothingFound')),
        found.length > 8 && h('div', { className: 'byp-presses' }, h('button', { type: 'button', className: 'byp-quiet', onClick: () => setAll(!all) }, all ? t('fewer') : t('showAll', { count: found.length }))),
    );
}

const marks = () => {
    try {
        return localStorage.getItem('byteprint.places') === 'on';
    } catch {
        return false;
    }
};
const mark = (on) => {
    if (on) localStorage.setItem('byteprint.places', 'on');
    else localStorage.removeItem('byteprint.places');
    location.reload();
};

export function Build() {
    const [on] = useState(marks);

    return h('div', { className: 'byp-stack' },
        h(Box, { title: t('start'), note: t('startText') },
            ['byp lab', 'byp init my-extension', 'byp convert my-extension.blueprint', 'byp create my-panel --template layout', 'byp dev --lab', 'byp package'].map((text, n) => h(Command, { key: text, text, about: t(`build_${n + 1}`) }))),
        h(Box, { title: t('places'), note: t('placesText') }, h(Switch, { checked: on, onChange: mark, label: t('placesShow') })),
        h(Finder, { title: t('slots', { count: SLOT_NAMES.length }), note: t('slotsText'), label: t('search'), items: SLOT_NAMES.map((name) => ({ name, copy: `slots.register('${name}', Component);` })) }),
        h(Finder, { title: t('parts', { count: parts.length }), note: t('partsText'), label: t('search'), items: parts.map((one) => ({ name: one.name, text: one.about, copy: `byp take ${one.name}` })) }),
    );
}
