import { Search } from 'lucide-react';
import type { ViewProps } from '@pterodactyl/sdk/theme';
import { menuItem } from './menuItem';

/** The search button in the menu. The panel's own search window opens from it. */
export default function SearchBox({ model, Default }: ViewProps<'app.search'>) {
    return (
        <>
            <button type='button' onClick={model.show} aria-keyshortcuts={model.shortcut.aria} className={menuItem}>
                <Search className='size-4' aria-hidden />
                Search
            </button>
            {/* Hides the panel's button. Its window is drawn elsewhere on the page. */}
            <div className='hidden'>
                <Default />
            </div>
        </>
    );
}
