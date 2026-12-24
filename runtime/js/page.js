// The extension's page under Admin. The HTML comes from its own view, this shows it and sends its forms.
import { createElement as h, useCallback, useEffect, useRef, useState } from 'react';
import { Alert, Checkbox, PageContentBlock, Spinner, http, httpErrorToHuman, toast } from '@pterodactyl/sdk';
import { conf, fill } from './runtime.js';

const base = `/api/admin/extensions/${conf.id}`;

export default function Page() {
    const box = useRef(null);
    const [state, setState] = useState({ busy: true });

    const show = useCallback((data) => {
        for (const { type, message } of data.alerts ?? []) {
            (({ danger: toast.error, success: toast.success, warning: toast.warning })[type] ?? toast.info)(message);
        }
        setState({ html: data.html ?? '' });
    }, []);
    const fail = useCallback((error) => {
        const wrong = error.response?.status === 422 && error.response.data?.errors;
        toast.error(httpErrorToHuman(error));
        setState((now) => (now.html === undefined ? { error: httpErrorToHuman(error) } : now));
        for (const field of box.current?.querySelectorAll('[name]') ?? []) {
            const bad = Array.isArray(wrong) && wrong.some((e) => (e.meta?.source_field ?? '') === field.name);
            field.toggleAttribute('aria-invalid', bad);
        }
    }, []);
    const load = useCallback((params) => http.get(`${base}/page`, { params }).then((answer) => show(answer.data)).catch(fail), [show, fail]);

    useEffect(() => {
        load(Object.fromEntries(new URLSearchParams(location.search)));
    }, [load]);
    useEffect(() => {
        if (box.current && state.html !== undefined) fill(box.current, state.html);
    }, [state.html]);

    const send = (event) => {
        const form = event.target;
        if (event.defaultPrevented || !(form instanceof HTMLFormElement) || form.target) return;
        // A form that goes somewhere else on purpose is left alone, apart from the page itself.
        const action = form.getAttribute('action') ?? '';
        const path = new URL(action, location.href).pathname;
        const start = [`/admin/extensions/${conf.id}`, `/panel/${conf.id}`, `${base}/page`].find((one) => path === one || path.startsWith(`${one}/`));
        const own = action === '' || start !== undefined;
        if (!own) return;
        event.preventDefault();
        const values = new FormData(form, event.nativeEvent.submitter);
        if ((form.getAttribute('method') ?? 'get').toLowerCase() === 'get') {
            load(Object.fromEntries(values));
            return;
        }
        const rest = action === '' ? '' : path.slice(start.length);
        http.post(`${base}/page${rest}`, values).then((answer) => show(answer.data ?? {})).catch(fail);
    };

    return h(PageContentBlock, { title: conf.name },
        h('header', { className: `${conf.id}-head` },
            h('div', {}, h('h1', {}, conf.name), h('p', {}, [conf.version, conf.author].filter(Boolean).join(' · '))),
            conf.website && h('a', { href: conf.website, target: '_blank', rel: 'noreferrer' }, 'Website'),
        ),
        state.busy && h(Spinner, { centered: true }),
        state.error && h(Alert, { type: 'danger' }, state.error),
        h('div', { ref: box, onSubmit: send, className: `${conf.id}-page`, hidden: state.html === undefined }),
        conf.serverPages && h(Eggs),
    );
}

/** The owner of the panel decides on which kinds of servers the pages are shown. */
function Eggs() {
    const [data, setData] = useState(null);
    const [chosen, setChosen] = useState([]);
    const take = (answer) => {
        setData(answer.data);
        setChosen(answer.data.chosen);
    };
    useEffect(() => {
        http.get(`${base}/byteprint/eggs`).then(take).catch((error) => toast.error(httpErrorToHuman(error)));
    }, []);
    if (!data) return null;
    const save = () => http.put(`${base}/byteprint/eggs`, { eggs: chosen }).then((answer) => {
        take(answer);
        toast.success('Saved.');
    }).catch((error) => toast.error(httpErrorToHuman(error)));

    return h('section', { className: `${conf.id}-eggs ${conf.id}-page` },
        h('h2', {}, 'Where its server pages show'),
        h('p', {}, chosen.length ? 'Only on servers with these eggs.' : 'On every server. Choose eggs to show them only there.'),
        h('div', {}, data.eggs.map((egg) => h('label', { key: egg.id },
            h(Checkbox, {
                checked: chosen.includes(egg.id),
                onChange: (on) => setChosen(on ? [...chosen, egg.id] : chosen.filter((id) => id !== egg.id)),
            }),
            egg.name,
        ))),
        h('button', { type: 'button', className: 'btn btn-primary', onClick: save }, 'Save'),
    );
}
