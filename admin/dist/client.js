import { SLOT_NAMES, definePterodactylExtension } from '@pterodactyl/sdk';
import { Place, showsPlaces } from './places.js';

// The panel loads this file only, so it brings the styles along.
const styles = document.createElement('link');
styles.rel = 'stylesheet';
styles.href = new URL('./client.css', import.meta.url).href;
document.head.append(styles);

export default definePterodactylExtension({
    setup({ screens, slots }) {
        screens.register('main', () => import('./page.js'));
        // Only in the browser of a developer who asked for it.
        if (showsPlaces()) {
            for (const name of SLOT_NAMES) slots.register(name, () => Place({ name }));
        }
    },
});
