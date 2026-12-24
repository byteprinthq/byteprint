import { Card, ServerContentBlock, useCurrentServerUuid } from '@pterodactyl/sdk';
import { useQuery } from '@tanstack/react-query';
import { http } from '@pterodactyl/sdk';

export default function Page() {
    const uuid = useCurrentServerUuid();
    const { data } = useQuery({
        queryKey: ['{identifier}', uuid],
        queryFn: () => http.get(`/api/client/servers/${uuid}/extensions/{identifier}/hello`).then((answer) => answer.data),
    });

    return (
        <ServerContentBlock title='{name}'>
            <Card title='{name}'>{data?.text ?? 'Loading'}</Card>
        </ServerContentBlock>
    );
}
