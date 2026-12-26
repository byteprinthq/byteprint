import { createElement as h } from 'react';
import { t } from './words.js';
import { copy } from './ui.js';

/** The name of a place, shown right there on the page. */
export default function Place({ name }) {
    const take = (event) => {
        event.preventDefault();
        event.stopPropagation();
        copy(`slots.register('${name}', Component);`);
    };

    return h('span', { className: 'byp-place', role: 'button', tabIndex: 0, dir: 'ltr', title: t('placeTake'), onClick: take, onKeyDown: (event) => event.key === 'Enter' && take(event) }, name);
}
