import './styles.css';
import { definePterodactylExtension } from '@pterodactyl/sdk';
import Welcome from './Welcome';

export default definePterodactylExtension({
    setup({ screens, slots }) {
        // "main" is the page declared in extension.json.
        screens.register('main', () => import('./Page'));
        // Any place from byp parts places works here.
        slots.register('dashboard.before', Welcome);
    },
});
