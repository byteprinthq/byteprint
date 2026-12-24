import { Alert, ServerContentBlock } from '@pterodactyl/sdk';
import { Slot, View, type ServerConsoleModel, type ViewProps } from '@pterodactyl/sdk/theme';

const notices: Record<NonNullable<ServerConsoleModel['notice']>, string> = {
    maintenance: 'The machine of this server is under maintenance. It cannot be controlled right now.',
    installing: 'This server is being installed. Most things wait until that is done.',
    transferring: 'This server is moving to another machine.',
};

/** Numbers on top, the console over the whole width, then the graphs. ServerFrame shows the power buttons. */
export default function ConsolePage({ model, active, className }: ViewProps<'page.server.console'>) {
    return (
        <ServerContentBlock title={active ? 'Console' : undefined} className={className}>
            {model.notice && (
                <Alert type='warning' className='mb-4'>
                    {notices[model.notice]}
                </Alert>
            )}
            <Slot name='server.console.before' data={model.server} />
            <View name='server.stats' className='mb-4' />
            <View name='server.terminal' />
            <View name='server.graphs' className='mt-4' />
            <Slot name='server.console.after' data={model.server} />
            {model.features.map((name) => (
                <View key={name} name={name} />
            ))}
        </ServerContentBlock>
    );
}
