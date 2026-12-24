// This file runs in the panel as it is: no build, no Node, no packages.
// h('div', { className: 'x' }, 'text') is what <div className="x">text</div> becomes.
import { createElement as h } from 'react';
import { Card, PageHeading, ServerContentBlock, definePterodactylExtension, useCurrentServerRequired } from '@pterodactyl/sdk';

function Page() {
    const server = useCurrentServerRequired();

    return h(ServerContentBlock, { title: '__NAME__' },
        h(PageHeading, { title: '__NAME__', description: 'A page of your own, in the look of the panel.' }),
        h(Card, { title: 'This server' }, server.attributes.name),
    );
}

export default definePterodactylExtension({
    setup({ screens }) {
        // "main" is the screen declared in extension.json.
        screens.register('main', () => Promise.resolve({ default: Page }));
    },
});
