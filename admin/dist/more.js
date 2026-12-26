// What the list offers and this panel does not have yet. Installing is done by byp on the machine, never by this page.
import { createElement as h, useState } from 'react';
import { Spinner } from '@pterodactyl/sdk';
import { byPurpose, gameNames, sets } from './known.js';
import { Search, matches } from './home.js';
import { Box, Command, Face, Out } from './ui.js';
import { aboutOf, ago, nameOf, t } from './words.js';

function Offer({ one }) {
    const [gone, setGone] = useState(false);

    return h('li', { className: 'byp-offer' },
        !gone && h('img', { className: 'byp-offer-picture', src: `/api/admin/extensions/byteprint/picture/${one.id}/page`, alt: '', loading: 'lazy', decoding: 'async', onError: () => setGone(true) }),
        h('div', { className: 'byp-offer-text' },
            h('div', { className: 'byp-offer-name' }, h(Face, { id: one.id, icon: null, size: 32 }), h('h3', {}, nameOf(one)), h('bdi', { className: 'byp-soft' }, one.version)),
            h('p', { className: 'byp-soft' }, aboutOf(one)),
            one.source && h(Out, { to: one.source }, t('readMore')),
            h(Command, { text: `sudo byp install ${one.id}` })));
}

const Offers = ({ title, some }) => some.length > 0 && h('section', { className: 'byp-group' }, h('h2', {}, title), h('ul', { className: 'byp-offers' }, some.map((one) => h(Offer, { key: one.id, one }))));

export default function More({ shelf, shelfPending, extensions, themes, notes, askAgain }) {
    const [words, setWords] = useState('');
    if (shelfPending) return h(Spinner, { centered: true });
    if (!shelf?.at) {
        const local = shelf?.why === 'local';

        return h('div', { className: 'byp-empty' }, h('p', {}, t(local ? 'listLocal' : 'listAway')), !local && h('button', { type: 'button', className: 'byp-main', onClick: askAgain }, t('tryAgain')), h(Command, { text: 'byp search' }));
    }
    const here = new Set([...extensions, ...themes].map((one) => one.id));
    const missing = shelf.extensions.filter((one) => !here.has(one.id));
    const found = missing.filter((one) => matches(one, words.trim()));
    const played = notes.games.filter((game) => sets[game]);
    const kits = Object.keys(sets).map((game) => {
        const kit = shelf.kits.find((one) => one.id === game);
        const ids = (kit?.extensions ?? sets[game]).filter((id) => shelf.extensions.some((one) => one.id === id));

        return { game, ids, left: ids.filter((id) => !here.has(id)), command: kit ? `sudo byp kit ${game}` : null };
    }).filter((one) => one.left.length > 0).sort((a, b) => (played.indexOf(a.game) + 1 || 99) - (played.indexOf(b.game) + 1 || 99));
    const fitting = new Set(played.flatMap((game) => sets[game]));
    const fits = found.filter((one) => fitting.has(one.id));

    return h('div', { className: 'byp-stack' },
        missing.length > 0 && h(Search, { value: words, onChange: setWords, label: t('searchList') }),
        missing.length === 0 && h('div', { className: 'byp-empty' }, h('p', {}, t('haveAll'))),
        !words.trim() && kits.length > 0 && h('section', { className: 'byp-group' }, h('h2', {}, t('perGame')),
            h('ul', { className: 'byp-kits' }, kits.map(({ game, ids, left, command }) => h('li', { key: game, className: 'byp-box' },
                h('h3', {}, t('everythingFor', { game: gameNames[game] })),
                h('div', { className: 'byp-kit-faces' }, ids.map((id) => h('span', { key: id, title: nameOf(shelf.extensions.find((one) => one.id === id)), className: here.has(id) ? 'byp-kit-here' : '' }, h(Face, { id, icon: null, size: 32 })))),
                h('p', { className: 'byp-soft' }, t('kitHave', { have: ids.length - left.length, all: ids.length })),
                h(Command, { text: command ?? `sudo byp install ${left.join(' ')}` }))))),
        h(Offers, { title: t('fits'), some: fits }),
        byPurpose(found.filter((one) => !fits.includes(one))).map(([group, some]) => h(Offers, { key: group, title: t(`group_${group}`), some })),
        words.trim() && found.length === 0 && h('div', { className: 'byp-empty' }, h('p', {}, t('nothingFound'))),
        h(Box, { title: t('ownFile') }, h(Command, { text: 'sudo byp install my-extension.byp', about: t('ownFileText') })),
        h('p', { className: 'byp-soft' }, t('listFrom', { time: ago(shelf.at) })),
    );
}
