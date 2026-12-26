import { Suspense, createElement as h, lazy } from 'react';
import { SLOT_NAMES, definePterodactylExtension } from '@pterodactyl/sdk';

// The panel loads this file on every page, so it is all there is: the page brings its own words and styles when it is opened.
const Place = lazy(() => import('./places.js'));
const shows = () => {
    try {
        return localStorage.getItem('byteprint.places') === 'on';
    } catch {
        return false;
    }
};

export default definePterodactylExtension({
    setup({ screens, slots }) {
        screens.register('main', () => import('./page.js'));
        // Only in the browser of a developer who asked for it.
        if (shows()) {
            for (const name of SLOT_NAMES) slots.register(name, () => h(Suspense, { fallback: null }, h(Place, { name })));
        }
    },
});
