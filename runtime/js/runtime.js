// Made by Byteprint from conf.yml. Change conf.yml, not this file.
import { createElement as h, useEffect, useRef } from 'react';
import { queryOptions, useSuspenseQuery } from '@tanstack/react-query';
import { http } from '@pterodactyl/sdk';
import conf from './conf.js';

export { conf };

const here = (file) => new URL(file, conf.built ? new URL('./', import.meta.url) : import.meta.url).href;

function style(file) {
    const link = document.createElement('link');
    link.rel = 'stylesheet';
    link.href = here(file);
    document.head.append(link);

    return link;
}

/** Puts HTML into a box and runs its scripts, as a page that is loaded would. */
export function fill(box, html) {
    box.innerHTML = html;
    const waiting = [];
    const listen = document.addEventListener;
    // The page is long loaded, so "when the page is ready" is now.
    document.addEventListener = function (type, run, options) {
        if (type === 'DOMContentLoaded') waiting.push(run);
        else listen.call(document, type, run, options);
    };
    try {
        for (const old of box.querySelectorAll('script')) {
            const script = document.createElement('script');
            for (const { name, value } of old.attributes) script.setAttribute(name, value);
            script.async = false;
            script.textContent = old.textContent;
            old.replaceWith(script);
        }
    } finally {
        document.addEventListener = listen;
    }
    for (const run of waiting) (run.handleEvent ?? run).call(document, new Event('DOMContentLoaded'));
}

function Wrapper({ address }) {
    const box = useRef(null);
    useEffect(() => {
        let here = true;
        http.get(address).then((answer) => here && box.current && fill(box.current, answer.data.html)).catch(() => undefined);

        return () => {
            here = false;
        };
    }, [address]);

    return h('div', { ref: box, className: `${conf.id}-page` });
}

/** The admin styles are only there while the admin area is open. */
function AdminStyle() {
    useEffect(() => {
        const link = style('./admin.css');

        return () => link.remove();
    }, []);

    return null;
}

const shown = (uuid) => queryOptions({
    queryKey: ['byteprint', conf.id, 'shown', uuid],
    queryFn: () => http.get(`/api/client/servers/${uuid}/extensions/${conf.id}/byteprint/shown`).then((answer) => answer.data.shown),
    staleTime: 60000,
});

export function useShownOnServer({ server }) {
    return useSuspenseQuery(shown(server.attributes.uuid)).data;
}

export const onlyAdmins = ({ user }) => Boolean((user.attributes ?? user).root_admin ?? (user.attributes ?? user).rootAdmin);
const useShownToAdmins = (context) => useShownOnServer(context) && onlyAdmins(context);

/** Registers all of conf.yml that is not a component of its own. */
export function start({ screens, slots }) {
    if (conf.style) style('./dashboard.css');
    if (conf.page) screens.register('byteprint-admin', () => import('./page.js'));
    if (conf.adminStyle) slots.register('panel.navigation.before', AdminStyle);
    if (conf.adminWrapper) slots.register('panel.navigation.after', () => h(Wrapper, { address: `/api/admin/extensions/${conf.id}/byteprint/wrapper` }));
    if (conf.wrapper) {
        const address = `/extensions/${conf.id}/byteprint/wrapper`;
        for (const place of ['nav.items.after', 'auth.login.after']) slots.register(place, () => h(Wrapper, { address }));
    }
}

export const visible = (area, admins) => (area === 'server' ? (admins ? useShownToAdmins : useShownOnServer) : onlyAdmins);
