import { NamedIcon } from '@pterodactyl/sdk';
import { Navigation, NavigationLink, Slot, type AppArea } from '@pterodactyl/sdk/theme';
import { menuItem } from './menuItem';

type Area = Exclude<AppArea, { kind: 'dashboard' }>;

/** Extensions add to these places. Keep them, or what they add disappears. */
function Added({ area, at }: { area: Area; at: 'before' | 'after' }) {
    if (area.kind === 'server') return <Slot name={`server.navigation.${at}`} data={area.server} />;
    if (area.kind === 'account') return <Slot name={`account.navigation.${at}`} />;
    return <Slot name={`panel.navigation.${at}`} />;
}

const titles = { account: 'Account', admin: 'Administration' };

/** The pages of where you are: a server, your account or the admin area. */
export default function AreaMenu({ area }: { area: AppArea }) {
    if (area.kind === 'dashboard') return null;
    const items = area.kind === 'server' && area.adminLink ? [...area.nav.items, area.adminLink] : area.nav.items;
    const title = area.kind === 'server' ? area.name : titles[area.kind];

    return (
        <nav aria-label={title} className='flex flex-col gap-1'>
            <p className='truncate px-3 pb-1 text-sm font-semibold'>{title}</p>
            <Added area={area} at='before' />
            <Navigation items={items}>
                {(item, { badge }) => (
                    <NavigationLink item={item} className={menuItem}>
                        {item.icon && <NamedIcon name={item.icon} size={16} aria-hidden />}
                        <span className='min-w-0 flex-1 truncate'>{item.label}</span>
                        {badge}
                    </NavigationLink>
                )}
            </Navigation>
            <Added area={area} at='after' />
        </nav>
    );
}
