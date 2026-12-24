<?php

namespace Byteprint\Runtime\__NS__;

use Illuminate\Console\Scheduling\Schedule;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\Event;
use Illuminate\Support\Facades\View;
use Pterodactyl\Events\Extensions\ExtensionRemoving;
use Pterodactyl\Extensions\ExtensionProvider;
use Pterodactyl\Services\Extensions\ExtensionRepository;
use Pterodactyl\Services\Extensions\ExtensionSettingDefinition;
use Pterodactyl\Services\Extensions\ExtensionSettingsDefinition;

/** Made by Byteprint from conf.yml. Change conf.yml, not this file. */
class Provider extends ExtensionProvider
{
    public function register(): void
    {
        $this->app->singleton(Library::class, fn ($app) => new Library($app->make(ExtensionRepository::class), '__ID__', $this->extensionPath()));

        foreach (['' => 'public', '_private' => 'private'] as $kind => $folder) {
            config(['filesystems.disks.byteprint'.$kind.':__ID__' => [
                'driver' => 'local',
                'root' => storage_path('app/byteprint/__ID__/'.$folder),
                'throw' => false,
            ]]);
        }
    }

    public function boot(): void
    {
        $conf = require __DIR__.'/conf.php';

        $this->registerApiRoutes();
        if (is_file($web = $this->extensionPath('routes', 'web.php'))) {
            $this->registerWebRoutes($web);
        }
        $this->registerAdminApiRoutes(__DIR__.'/routes/admin.php');
        $this->registerServerApiRoutes(__DIR__.'/routes/server.php');
        $this->registerWebRoutes(__DIR__.'/routes/web.php');

        $this->loadExtensionViews();
        View::composer('ext-__ID__::*', function ($view): void {
            $library = $this->app->make(Library::class);
            $view->with($view->getData() + ['blueprint' => $library, 'byteprint' => $library, 'root' => '/panel/__ID__']);
        });

        if ($conf['settings'] !== []) {
            $this->registerSettings(new ExtensionSettingsDefinition($this->settings(), array_map($this->setting(...), $conf['settings'])));
        }
        if ($conf['permissions'] !== []) {
            $this->registerPermissions($conf['name'], $conf['permissions']);
        }
        if ($conf['commands'] !== []) {
            $this->registerCommands(array_column($conf['commands'], 'class'));
            $this->registerSchedule(function (Schedule $schedule) use ($conf): void {
                foreach ($conf['commands'] as $command) {
                    if ($command['cron'] !== null) {
                        $schedule->command($command['name'])->cron($command['cron'])->withoutOverlapping();
                    }
                }
            });
            foreach (array_filter($conf['commands'], fn (array $command): bool => $command['removing']) as $command) {
                Event::listen(ExtensionRemoving::class, function (ExtensionRemoving $event) use ($command): void {
                    // Whatever goes wrong in there, the extension can still be removed.
                    if ($event->manifest->id === '__ID__') {
                        rescue(fn () => Artisan::call($command['name']));
                    }
                });
            }
        }
    }

    /** @param array<string, mixed> $setting */
    private function setting(array $setting): ExtensionSettingDefinition
    {
        $made = ExtensionSettingDefinition::make($setting['key'], $setting['key'], $setting['default'], $setting['rules'])->label($setting['label']);
        if ($setting['help'] !== null) {
            $made = $made->help($setting['help']);
        }
        if ($setting['type'] === 'textarea') {
            $made = $made->textarea(5000);
        } elseif ($setting['type'] !== 'text') {
            $made = $made->field($setting['type'], $setting['options']);
        }

        return $setting['frontend'] ? $made->frontend() : $made;
    }
}
