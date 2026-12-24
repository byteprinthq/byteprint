import { useEffect, useState } from 'react';
import { LogOut, Menu, Moon, Sun } from 'lucide-react';
import { Avatar, NamedIcon, PanelLink, SpinnerOverlay, cn, usePanelLocation } from '@pterodactyl/sdk';
import { Main, Slot, View, type ViewProps } from '@pterodactyl/sdk/theme';
import AreaMenu from './AreaMenu';
import { menuItem } from './menuItem';

/** Everything around the page: a menu at the side, and behind a button on phones. */
export default function Frame({ model, children }: ViewProps<'layout.app'>) {
    const { brand, user, scheme, setScheme } = model;
    const [open, setOpen] = useState(false);
    const { pathname } = usePanelLocation();
    const Scheme = scheme === 'dark' ? Sun : Moon;

    useEffect(() => setOpen(false), [pathname]);

    const name = brand.logoUrl ? <img src={brand.logoUrl} alt={brand.name} className='h-8 w-auto' /> : brand.name;

    return (
        <div className='frame min-h-dvh lg:flex'>
            <SpinnerOverlay visible={model.signingOut} fixed />
            <div className='sticky top-0 z-20 flex h-14 items-center justify-between border-b border-border bg-sidebar px-4 lg:hidden'>
                <PanelLink destination={{ to: '/' }} className='truncate text-lg font-semibold text-foreground no-underline'>
                    {name}
                </PanelLink>
                <button type='button' aria-label='Menu' aria-expanded={open} aria-controls='menu' onClick={() => setOpen(!open)} className={menuItem}>
                    <Menu className='size-5' aria-hidden />
                </button>
            </div>
            <aside
                id='menu'
                className={cn(
                    'flex-col gap-6 border-border *:shrink-0 bg-sidebar p-4 max-lg:border-b lg:sticky lg:top-0 lg:flex lg:h-dvh lg:w-sidebar lg:shrink-0 lg:overflow-y-auto',
                    open ? 'flex' : 'hidden'
                )}
            >
                <PanelLink
                    destination={{ to: '/' }}
                    className='hidden h-10 items-center px-3 text-lg font-semibold text-foreground no-underline lg:flex'
                >
                    {name}
                </PanelLink>
                <nav aria-label='Main' className='flex flex-col gap-1'>
                    <Slot name='nav.items.before' />
                    {model.links.map((link) => (
                        <PanelLink key={link.id} destination={link.destination} exact={link.exact} className={menuItem}>
                            <NamedIcon name={link.icon} size={16} aria-hidden />
                            {link.label}
                        </PanelLink>
                    ))}
                    <View name='app.search' />
                    <Slot name='nav.items.after' />
                </nav>
                <AreaMenu area={model.area} />
                <div className='mt-auto flex items-center gap-2 border-t border-border pt-4'>
                    <Avatar name={user.uuid} size={28} />
                    <span className='min-w-0 flex-1 truncate text-sm'>{user.username}</span>
                    {setScheme && (
                        <button
                            type='button'
                            aria-label={scheme === 'dark' ? 'Use the light look' : 'Use the dark look'}
                            onClick={() => setScheme(scheme === 'dark' ? 'light' : 'dark')}
                            className={menuItem}
                        >
                            <Scheme className='size-4' aria-hidden />
                        </button>
                    )}
                    <button type='button' aria-label='Sign out' onClick={model.signOut} className={menuItem}>
                        <LogOut className='size-4' aria-hidden />
                    </button>
                </div>
            </aside>
            <Main className='min-w-0 flex-1'>{children}</Main>
        </div>
    );
}
