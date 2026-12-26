// The page of one extension: everything about it, always in the same order.
import { createElement as h, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Dialog, Switch, http, httpErrorToHuman } from '@pterodactyl/sdk';
import { gameNames, groupOf } from './known.js';
import Form from './form.js';
import { settingsOf } from './home.js';
import { Trouble, stateOf } from './trouble.js';
import { Box, Command, Dot, Face, Go, Icon, Lines, Open, Out, useAction } from './ui.js';
import { aboutOf, day, has, language, list, nameOf, t } from './words.js';

const picture = (id, name) => `/api/admin/extensions/byteprint/picture/${id}/${name}`;

function Pictures({ id, name, names }) {
    const [shown, setShown] = useState(null);

    return h('div', { className: 'byp-pictures', role: 'group', 'aria-label': t('pictures') },
        names.map((one, n) => h('button', { key: one, type: 'button', onClick: () => setShown(one), 'aria-label': t('pictureLarge', { number: n + 1 }) }, h('img', { src: picture(id, one), alt: '', loading: 'lazy', decoding: 'async' }))),
        h(Dialog, { open: shown !== null, title: name, onClose: () => setShown(null) }, shown && h('img', { className: 'byp-large', src: picture(id, shown), alt: '' })));
}

const Row = ({ label, children }) => h('div', { className: 'byp-pair' }, h('dt', {}, label), h('dd', {}, children));
const games = (names) => list(names.map((name) => gameNames[name] ?? (has(`game_${name}`) ? t(`game_${name}`) : name)));

export default function One({ id, part, extensions, themes, notes, shelf, refresh, studio }) {
    const [busy, run] = useAction(refresh);
    const more = useQuery({ queryKey: ['byteprint', 'one', id], queryFn: () => http.get(`/api/admin/extensions/byteprint/one/${id}`).then((answer) => answer.data) });
    const theme = themes.find((one) => one.id === id);
    const one = extensions.find((other) => other.id === id) ?? (theme && { ...theme, enabled: theme.active, error: null });
    const listed = shelf?.extensions.find((other) => other.id === id);
    const back = h(Go, { className: 'byp-back' }, h(Icon, { name: 'chevron-left' }), t('all'));
    if (!one) return h('div', { className: 'byp-stack' }, back, h('div', { className: 'byp-empty' }, h('p', {}, t('notHere')), h(Command, { text: `sudo byp install ${id}` })));

    const name = nameOf(one);
    const [tone, state] = stateOf(one, notes);
    const pages = one.enabled ? settingsOf(one, notes) : [];
    const own = notes.pages?.[id];
    const form = one.enabled && !theme && notes.forms?.includes(id);
    const newer = listed && isNewer(listed.version, one.version) ? listed : null;
    const info = more.data;
    const source = info?.links?.source ?? listed?.source;
    const news = newer?.notes ?? info?.news ?? (listed?.version === one.version ? listed.notes : null);

    return h('div', { className: 'byp-stack' },
        back,
        h('header', { className: 'byp-one-head' },
            h(Face, { id, icon: one.icon, size: 64 }),
            h('div', { className: 'byp-one-name' }, h('h2', {}, name), h('p', { className: 'byp-soft' }, h(Dot, { tone }), t(state), h('bdi', {}, one.version), one.author && h('span', {}, t('by', { name: one.author })))),
            h('div', { className: 'byp-presses' },
                pages.map((page) => h(Open, { key: page.path, path: page.path, className: 'byp-main' }, pages.length > 1 && page.label ? page.label : t(state === 'stateWaits' ? 'setUp' : 'settings'))),
                theme
                    ? !theme.active && h('button', { type: 'button', className: 'byp-main', disabled: busy !== null || !!theme.problem, onClick: () => run('use', `/api/admin/themes/${id}/activate`, t('themeUsed', { name })) }, t('use'))
                    : h(Switch, { checked: one.enabled, disabled: busy !== null, 'aria-label': t('switchName', { name }), onChange: (on) => run('switch', `/api/admin/extensions/${id}/${on ? 'enable' : 'disable'}`, t(on ? 'isOn' : 'isOff', { name })) }))),
        one.error && h('section', { className: 'byp-box byp-needs' }, h('ul', { className: 'byp-need-list' }, h(Trouble, { one, refresh, face: false }))),
        more.error && h('p', { className: 'byp-soft', role: 'alert' }, httpErrorToHuman(more.error)),
        h('div', { className: 'byp-two' },
            h('div', { className: 'byp-stack' },
                h(Box, { title: t('whatItIs') }, h('p', { className: 'byp-text' }, aboutOf(one)), info?.pictures.length > 0 && h(Pictures, { id, name, names: info.pictures })),
                h(Box, { title: t('settings'), id: 'byp-settings' },
                    (!form || own) && h('p', { className: 'byp-text' }, !one.enabled && !theme ? t('settingsOff') : own ? t('settingsPage') : t('settingsNone')),
                    pages.length > 0 && h('div', { className: 'byp-presses' }, pages.map((page) => h(Open, { key: page.path, path: page.path }, page.label ?? t('open')))),
                    form && h(Form, { key: id, id, name, focus: part === 'settings' })),
                info && !theme && h(Box, { title: t('whereAndWho') }, h('dl', { className: 'byp-pairs' },
                    h(Row, { label: t('shownOn') }, info.server.length ? (Array.isArray(info.games) ? games(info.games) : t('everyServer')) : info.account.length ? t('ownPages') : t('adminOnly')),
                    info.server.length > 0 && h(Row, { label: t('openFor') }, info.plans ? h(Open, { path: 'plans', className: 'byp-link' }, t('openPlans')) : t('noPlans')),
                    h(Row, { label: t('whoMay') }, info.server.length ? t('ownersAndHelpers') : info.account.length ? t('everyPerson') : t('administrators')),
                    info.rights.length > 0 && h(Row, { label: t('rights') }, h('details', { className: 'byp-details' }, h('summary', {}, t('rightsCount', { count: info.rights.length })), h('ul', { className: 'byp-lines' }, info.rights.map((right) => h('li', { key: right }, right))))))),
                news && h(Box, { title: t(newer ? 'newsNext' : 'news', { version: newer?.version ?? one.version }) }, language !== 'en' && h('p', { className: 'byp-soft' }, t('newsEnglish')), h(Lines, { text: news }))),
            h('div', { className: 'byp-stack' },
                h(Box, { title: t('version') },
                    h('dl', { className: 'byp-pairs byp-pairs-thin' }, h(Row, { label: t('installed') }, h('bdi', {}, one.version)), listed && !isNewer(one.version, listed.version) && h(Row, { label: t('newest') }, h('bdi', {}, listed.version), listed.date && h('span', { className: 'byp-soft' }, day(listed.date)))),
                    newer ? h(Command, { text: `sudo byp update ${id}` }) : listed?.version === one.version && h('p', { className: 'byp-soft' }, t('upToDate'))),
                h(Box, { title: t('offOrAway') },
                    h('p', { className: 'byp-text' }, theme ? t('themeOff') : t('offKeeps')),
                    info?.needed.length > 0 && h('p', { className: 'byp-text' }, t('neededBy', { names: list(info.needed) })),
                    theme?.active && h(Command, { text: 'sudo byp theme classic' }),
                    h(Command, { text: `sudo byp remove ${id}`, about: t('removeText') })),
                info && h(Box, { title: t('data') }, h('dl', { className: 'byp-pairs byp-pairs-thin' },
                    h(Row, { label: t('folder') }, h('code', { dir: 'ltr' }, info.folder)),
                    h(Row, { label: t('storedSettings') }, String(info.settings)),
                    h(Row, { label: t('tables') }, info.tables.length ? h('details', { className: 'byp-details' }, h('summary', {}, String(info.tables.length)), info.tables.map((table) => h('code', { key: table, dir: 'ltr' }, table))) : t('noTables')))),
                h(Box, { title: t('links') }, h('ul', { className: 'byp-links' },
                    source && h('li', {}, h(Out, { to: source }, t('guide'))),
                    source && h('li', {}, h(Out, { to: `${source}/issues` }, t('report'))),
                    info?.links?.website && h('li', {}, h(Out, { to: info.links.website }, t('website'))),
                    h('li', {}, h(Out, { to: 'https://zrzur.cc/zrzur' }, t('ask'))),
                    studio && theme?.active && h('li', {}, h(Open, { path: studio.path, className: 'byp-link' }, studio.label))),
                    info?.license && h('p', { className: 'byp-soft' }, t('license', { name: info.license }))))),
    );
}

/** 1.10.0 is newer than 1.9.2, and a finished version newer than its trial. */
export function isNewer(a, b) {
    const parts = (text) => { const [main, trial] = String(text).split('+')[0].split('-'); return [...main.split('.').map(Number), trial ? 0 : 1]; };
    const [x, y] = [parts(a), parts(b)];
    const n = x.findIndex((part, i) => part !== (y[i] ?? 0));

    return n >= 0 && x[n] > (y[n] ?? 0);
}
