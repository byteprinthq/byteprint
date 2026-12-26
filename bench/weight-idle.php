<?php

// How many jobs of extensions would run in this minute: those of every minute that do not say no when they are asked. Runs none of them.
use Illuminate\Console\Scheduling\Schedule;
use Illuminate\Contracts\Console\Kernel;

require '/app/vendor/autoload.php';
$app = require '/app/bootstrap/app.php';
$kernel = $app->make(Kernel::class);
$kernel->bootstrap();
// Only with the commands the schedule is there.
$kernel->all();
$names = [];
foreach ($app->make(Schedule::class)->events() as $job) {
    $name = $job->command === null ? (string) $job->description : trim((string) preg_replace("~^.*artisan'? ~", '', $job->command));
    if ($job->expression === '* * * * *' && ! str_starts_with($name, 'p:') && $job->filtersPass($app)) {
        $names[] = $name;
    }
}
echo 'idle_jobs ', count($names), $names === [] ? '' : ' '.implode(' ', $names), "\n";
