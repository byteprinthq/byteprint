import { Card, PageHeading, ServerContentBlock, useCurrentServerRequired } from '@pterodactyl/sdk';

export default function Page() {
    const server = useCurrentServerRequired();

    return (
        <ServerContentBlock title='__NAME__'>
            <PageHeading title='__NAME__' description='A page of your own, in the look of the panel.' />
            <Card title='This server'>
                <p className='__PREFIX__:text-foreground'>{server.attributes.name}</p>
            </Card>
        </ServerContentBlock>
    );
}
