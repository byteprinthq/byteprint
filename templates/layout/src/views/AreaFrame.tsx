import type { ReactNode } from 'react';
import { Main } from '@pterodactyl/sdk/theme';

/** Frame draws the menu of a server, the account and the admin area. Here is only the page. */
export default function AreaFrame({ children }: { children?: ReactNode }) {
    return <Main>{children}</Main>;
}
