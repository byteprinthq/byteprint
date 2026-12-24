import { lazyView, type ThemeViews } from '@pterodactyl/sdk/theme';
import SignInLayout from './views/SignInLayout';

/**
 * Every part of the panel this theme draws itself. A part that is not here keeps the panel's own look.
 * See them all: byp parts. Bring one here to change it: byp take <part>.
 */
export const parts: ThemeViews = {
    // The frame around everything. The sidebar shows the menu of every area, so the areas only place their page.
    'layout.app': lazyView(() => import('./views/Frame')),
    'layout.server': lazyView(() => import('./views/ServerFrame')),
    'layout.account': lazyView(() => import('./views/AreaFrame')),
    'layout.admin': lazyView(() => import('./views/AreaFrame')),
    // Shown before anything else is loaded, so it is not lazy.
    'layout.auth': SignInLayout,
    'dashboard.serverList': lazyView(() => import('./views/ServerGrid')),
    'dashboard.serverCard': lazyView(() => import('./views/ServerCard')),
    'page.server.console': lazyView(() => import('./views/ConsolePage')),
    'server.stats': lazyView(() => import('./views/ServerNumbers')),
    'app.search': lazyView(() => import('./views/SearchBox')),
    // byp take adds lines above this one.
};
