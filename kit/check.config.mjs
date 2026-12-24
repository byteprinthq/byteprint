// Written by byp. It is replaced on every check, so change nothing here.
import { defineConfig } from 'vitest/config';
import { pterodactylTestAliases, pterodactylTestDirectory, pterodactylTestSetup } from '@pterodactyl/sdk/vitest';

export default defineConfig({
    server: { fs: { allow: [process.cwd(), pterodactylTestDirectory] } },
    resolve: { alias: pterodactylTestAliases() },
    test: { environment: 'jsdom', setupFiles: [pterodactylTestSetup], include: ['.kit/check.spec.tsx'],
        // A busy computer is no broken part.
        testTimeout: 60_000, hookTimeout: 60_000 },
});
