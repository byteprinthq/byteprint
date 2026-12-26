// The pieces the page is made of. This runs in the panel as it is: h('p', {}, 'text') is what <p>text</p> becomes.
import { createContext, createElement as h, useContext, useState } from 'react';
import { NamedIcon, PanelLink, http, httpErrorToHuman, toast } from '@pterodactyl/sdk';
import { t } from './words.js';

const sheet = document.createElement('link');
sheet.rel = 'stylesheet';
sheet.href = new URL('./client.css', import.meta.url).href;
// The page waits for its styles, so nobody sees it without them.
await new Promise((done) => {
    sheet.onload = sheet.onerror = done;
    document.head.append(sheet);
});

export function copy(text) {
    const done = () => toast.success(t('copied'));
    // Without https the browser has no clipboard; the text can still be marked by hand.
    if (navigator.clipboard) navigator.clipboard.writeText(text).then(done, () => toast.error(t('copyRefused')));
    else toast.error(t('copyHttps'));
}

export const Icon = ({ name, size = 18 }) => h(NamedIcon, { name, size, className: 'byp-icon', 'aria-hidden': true });

export const Dot = ({ tone, label }) => h('span', { className: `byp-dot byp-dot-${tone}`, role: label ? 'img' : undefined, 'aria-label': label, title: label, 'aria-hidden': label ? undefined : true });

export const Box = ({ title, note, id, className = '', children }) => h('section', { id, className: `byp-box ${className}` },
    title && h('header', { className: 'byp-box-head' }, h('h2', {}, title), note && h('p', { className: 'byp-soft' }, note)), children);

/** Another page of the panel. */
export const Open = ({ path, className = 'byp-quiet', children, ...rest }) => h(PanelLink, { destination: { to: `/panel/${path}` }, className, ...rest }, children);

/** Another view of this page. Each has its own address, so the browser's way back works. */
export const Go = ({ to = {}, children, ...rest }) => h(PanelLink, { destination: { extension: 'byteprint', screen: 'main', search: to }, ...rest }, children);

export const Out = ({ to, className = 'byp-link', children }) => h('a', { href: to, target: '_blank', rel: 'noreferrer noopener', className }, children);

let place = '';
/** With several panels on one machine, every command has to say which one it means. */
export const say = (at) => { place = typeof at === 'string' && /^[\w./:\\-]{1,200}$/.test(at) ? ` --panel ${at}` : ''; };

export function Command({ text: plain, about }) {
    const text = plain.startsWith('sudo byp ') ? plain + place : plain;


    return h('div', { className: 'byp-command' },
        about && h('p', { className: 'byp-soft' }, about),
        h('div', { className: 'byp-command-line' }, h('code', { dir: 'ltr', title: text }, text),
            h('button', { type: 'button', className: 'byp-quiet', onClick: () => copy(text), 'aria-label': `${t('copy')}: ${text}` }, t('copy'))));
}

/** The pictures of all that is installed, by name. Nothing until they are here. */
export const Icons = createContext(null);

/** The picture an extension brings, else the sign it named, else a plain one. */
export function Face({ id, icon, size = 40 }) {
    const all = useContext(Icons);
    const [tries, setTries] = useState(0);
    const box = { width: size, height: size };
    if (!all) return h('span', { className: 'byp-face', style: box });
    const ways = [all[id], `/api/admin/extensions/byteprint/picture/${id}/icon`].filter(Boolean);
    if (!ways[tries]) return h('span', { className: 'byp-face', style: box }, h(NamedIcon, { name: icon && !icon.includes('.') ? icon : 'puzzle', size: Math.round(size * 0.7), 'aria-hidden': true }));

    return h('img', { className: 'byp-face', style: box, src: ways[tries], alt: '', loading: 'lazy', decoding: 'async', onError: () => setTries(tries + 1) });
}

export const Fact = ({ label, tone, children }) => h('div', { className: 'byp-fact' }, h('dt', {}, label), h('dd', {}, tone && h(Dot, { tone }), children));

/** Presses that change something for everyone: one at a time, and the page is read anew after each. */
export function useAction(refresh) {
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

/** Text of others as they wrote it, only its lines. */
export const Lines = ({ text }) => {
    const lines = text.split('\n').map((line) => line.trim()).filter(Boolean);

    return h('ul', { className: 'byp-lines', dir: 'ltr' }, lines.map((line, n) => h('li', { key: n }, line.replace(/^[-*]\s+/, '').replace(/[*`]/g, ''))));
};
