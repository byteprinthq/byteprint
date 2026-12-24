import { Main, View, type ViewProps } from '@pterodactyl/sdk/theme';

/** Above every page of a server: its name and the power buttons. Parts named server.* only work inside this frame. */
export default function ServerFrame({ model, children }: ViewProps<'layout.server'>) {
    return (
        <Main>
            <header className='page-width my-4 flex flex-wrap items-center justify-between gap-4 sm:mt-6'>
                <h1 className='min-w-0 truncate text-2xl font-semibold'>{model.name}</h1>
                {/* No power buttons while the server is installed, moved or suspended. */}
                {model.conflict === null && <View name='server.power' />}
            </header>
            {children}
        </Main>
    );
}
