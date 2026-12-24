import { Main, type ViewProps } from '@pterodactyl/sdk/theme';

/** The frame of the sign-in pages. Import nothing from '@pterodactyl/sdk' here, so it shows at once. */
export default function SignInLayout({ model, children }: ViewProps<'layout.auth'>) {
    const { brand } = model;

    return (
        <div className='flex min-h-dvh flex-col lg:flex-row'>
            <section className='flex items-end bg-sidebar p-6 lg:w-2/5 lg:p-12'>
                {brand.logoUrl ? (
                    <img src={brand.logoUrl} alt={brand.name} className='h-10 w-auto' />
                ) : (
                    <p className='text-2xl font-semibold lg:text-4xl'>{brand.name}</p>
                )}
            </section>
            <Main className='flex flex-1 items-center justify-center p-6'>
                <div className='w-full max-w-xl'>{children}</div>
            </Main>
        </div>
    );
}
