<?php

namespace Byteprint\Admin;

use Pterodactyl\Extensions\ExtensionProvider;

class ByteprintProvider extends ExtensionProvider
{
    public function register(): void
    {
    }

    public function boot(): void
    {
        $this->registerCommands([NoteCommand::class]);
        $this->registerApiRoutes();
    }
}
