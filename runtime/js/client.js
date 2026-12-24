import { definePterodactylExtension } from '@pterodactyl/sdk';
import { start } from './runtime.js';

export default definePterodactylExtension({ setup: start });
