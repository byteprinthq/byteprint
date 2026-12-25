<?php

namespace Byteprint\Admin;

use Pterodactyl\Extensions\ExtensionProvider;

class ByteprintProvider extends ExtensionProvider
{
    public function register(): void
    {
        Quick::keep($this->app);
    }

    public function boot(): void
    {
        $this->registerCommands([NoteCommand::class]);
        $this->registerApiRoutes();
    }
}
