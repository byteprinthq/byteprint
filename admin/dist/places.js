import { createElement as h } from 'react';
import { toast } from '@pterodactyl/sdk';

const KEY = 'byteprint.places';

export function showsPlaces() {
    try {
        return localStorage.getItem(KEY) === 'on';
    } catch {
        return false;
    }
}

export function showPlaces(on) {
    if (on) localStorage.setItem(KEY, 'on');
    else localStorage.removeItem(KEY);
    location.reload();
}

export function copy(text) {
    const done = () => toast.success('Copied.');
    // Without https the browser has no clipboard; the text can still be marked by hand.
    if (navigator.clipboard) navigator.clipboard.writeText(text).then(done, () => toast.error('Your browser did not allow copying.'));
    else toast.error('Copying needs https. Mark the text and copy it.');
}

/** The name of a place, shown right there on the page. */
export function Place({ name }) {
    const take = (event) => {
        event.preventDefault();
        event.stopPropagation();
        copy(`slots.register('${name}', Component);`);
    };

    return h('span', {
        className: 'byp-place',
        role: 'button',
        tabIndex: 0,
        title: 'Copy the line that adds something here',
        onClick: take,
        onKeyDown: (event) => event.key === 'Enter' && take(event),
    }, name);
}
