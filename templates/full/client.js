// This file runs in the panel as it is: no build, no Node, no packages.
// h('div', { className: 'x' }, 'text') is what <div className="x">text</div> becomes.
import { createElement as h } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Alert, Card, PageHeading, ServerContentBlock, Spinner, definePterodactylExtension, http, httpErrorToHuman } from '@pterodactyl/sdk';

function Status() {
    const { data, error, isPending } = useQuery({
        queryKey: ['__ID__', 'status'],
        queryFn: () => http.get('/api/client/extensions/__ID__/status').then((answer) => answer.data),
    });
    if (isPending) return h(Spinner);
    if (error) return h(Alert, { type: 'danger' }, httpErrorToHuman(error));

    return h(Card, { title: 'Answer from your PHP code' }, data.message);
}

function Page() {
    return h(ServerContentBlock, { title: '__NAME__' },
        h(PageHeading, { title: '__NAME__', description: 'A page that asks its own API.' }),
        h(Status),
    );
}

export default definePterodactylExtension({
    setup({ screens }) {
        // "main" is the screen declared in extension.json.
        screens.register('main', () => Promise.resolve({ default: Page }));
    },
});
