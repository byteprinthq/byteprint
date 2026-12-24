// This file runs in the panel as it is: no build, no Node, no packages.
// h('div', { className: 'x' }, 'text') is what <div className="x">text</div> becomes.
import { createElement as h } from 'react';
import { Alert, definePterodactylExtension } from '@pterodactyl/sdk';

export default definePterodactylExtension({
    setup({ config, slots }) {
        function Message() {
            if (!config.message) return null;

            // Text given to h() is shown as text, never as HTML.
            return h('div', { style: { marginBottom: '1rem' } },
                h(Alert, { type: config.kind ?? 'info', title: config.title || undefined }, config.message),
            );
        }

        slots.register('dashboard.before', Message);
    },
});
