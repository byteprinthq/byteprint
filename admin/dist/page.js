import { createElement as h, useEffect, useRef } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Alert, PageContentBlock, Spinner, http, httpErrorToHuman, usePanelLocation } from '@pterodactyl/sdk';
import Home from './home.js';
import More from './more.js';
import One, { isNewer } from './one.js';
import { Build, History, Themes } from './rest.js';
import { Go, Icons, Open, Out, say } from './ui.js';
import { direction, language, t } from './words.js';

const tabs = { overview: Home, more: More, themes: Themes, history: History, build: Build };
const ask = (key, address, rest) => ({ queryKey: ['byteprint', key], queryFn: () => http.get(address).then((answer) => answer.data), ...rest });

function Mark() {
    const square = (x, y, piece) => h('rect', { key: `${x}${y}`, x, y, width: 26, height: 26, rx: 5, className: piece ? 'byp-mark-piece' : 'byp-mark-square' });

    return h('svg', { viewBox: '0 0 65 67', className: 'byp-mark', 'aria-hidden': true }, square(0, 10), square(0, 39), square(29, 39), square(37, 2, true));
}

export default function Page() {
    const { search } = usePanelLocation();
    const id = typeof search.extension === 'string' && /^[a-z0-9-]{1,64}$/.test(search.extension) ? search.extension : null;
    // Addresses of before: #themes.
    const tab = [search.tab, location.hash.slice(1)].find((name) => Object.hasOwn(tabs, name)) ?? 'overview';
    const notes = useQuery(ask('notes', '/api/admin/extensions/byteprint/notes'));
    const extensions = useQuery(ask('extensions', '/api/admin/extensions'));
    const themes = useQuery(ask('themes', '/api/admin/themes'));
    // The list is somewhere else in the world: nothing here waits for it.
    const shelf = useQuery(ask('list', '/api/admin/extensions/byteprint/list', { staleTime: 600000, retry: false }));
    const icons = useQuery(ask('icons', `/api/admin/extensions/byteprint/icons?v=${notes.data?.icons}`, { enabled: Boolean(notes.data), staleTime: Infinity, retry: false }));
    const all = [notes, extensions, themes];
    const error = all.find((query) => query.error)?.error;
    const row = useRef(null);
    // On a phone the row of tabs is wider than the screen.
    useEffect(() => {
        row.current?.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    }, [tab, id]);
    const looks = (themes.data?.data ?? []).map((one) => one.attributes ?? one);
    const active = looks.find((one) => one.active);
    const installed = (extensions.data?.data ?? []).filter((one) => one.id !== 'byteprint' && !looks.some((look) => look.id === one.id));
    const offered = new Map((shelf.data?.extensions ?? []).map((one) => [one.id, one]));
    const data = {
        id,
        part: search.part,
        notes: notes.data,
        extensions: installed,
        themes: looks,
        preview: themes.data?.meta?.preview,
        // A theme with a page of its own under Admin: that is where it is designed.
        studio: active && notes.data?.pages?.[active.id]?.[0],
        shelf: shelf.data,
        shelfPending: shelf.isPending,
        askAgain: () => shelf.refetch(),
        updates: [...installed, ...looks].map((one) => offered.get(one.id)).filter((one) => one && isNewer(one.version, [...installed, ...looks].find((other) => other.id === one.id).version)),
        refresh: () => Promise.all(all.map((query) => query.refetch())),
    };
    say(notes.data?.state?.at);
    const View = id ? One : tabs[tab];

    return h(PageContentBlock, { title: 'Byteprint' },
        h('div', { className: 'byp-page', dir: direction, lang: language },
            h('header', { className: 'byp-head' }, h(Mark), h('h1', {}, 'Byteprint'), notes.data?.state?.byp && h('bdi', { className: 'byp-soft' }, notes.data.state.byp)),
            h('nav', { className: 'byp-tabs', 'aria-label': 'Byteprint', ref: row },
                Object.keys(tabs).map((name) => h(Go, { key: name, to: name === 'overview' ? {} : { tab: name }, className: 'byp-tab', 'aria-current': tab === name && !id ? 'page' : undefined, 'data-on': tab === name ? '' : undefined }, t(`tab_${name}`))),
                data.studio && h(Open, { path: data.studio.path, className: 'byp-tab' }, data.studio.label)),
            error ? h(Alert, { type: 'danger' }, httpErrorToHuman(error)) : all.some((query) => query.isPending) ? h(Spinner, { centered: true }) : h('div', { key: id ?? tab, className: 'byp-view' }, h(Icons.Provider, { value: icons.data ?? (icons.isError ? {} : null) }, h(View, data))),
            h('footer', { className: 'byp-foot' }, h(Out, { to: 'https://zrzur.com' }, t('madeBy')), h(Out, { to: 'https://zrzur.cc/zrzur' }, t('help')))),
    );
}
