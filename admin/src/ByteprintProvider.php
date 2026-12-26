<?php

namespace Byteprint\Admin;

use Illuminate\Console\Scheduling\Schedule;
use Pterodactyl\Extensions\ExtensionProvider;

class ByteprintProvider extends ExtensionProvider
{
    public function register(): void
    {
        Guard::watch($this->app);
        Bridge::build();
        Quick::keep($this->app);
    }

    public function boot(): void
    {
        $this->registerCommands([NoteCommand::class]);
        $this->registerApiRoutes();
        $this->registerSchedule(static function (Schedule $schedule): void {
            $schedule->call(Dates::settle(...))->name('byteprint:dates')->everyTenMinutes();
        });
    }
}
