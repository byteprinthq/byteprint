<?php

// weight-switch.php off "<names that stay on>" | on "<names>": switches extensions with the panel's own commands, all in one run of PHP.
use Illuminate\Contracts\Console\Kernel;
use Illuminate\Support\Facades\DB;
use Symfony\Component\Console\Input\ArrayInput;
use Symfony\Component\Console\Output\NullOutput;

require '/app/vendor/autoload.php';
$app = require '/app/bootstrap/app.php';
$kernel = $app->make(Kernel::class);
$kernel->bootstrap();
[$way, $names] = [$argv[1], preg_split('/\s+/', trim($argv[2] ?? ''), -1, PREG_SPLIT_NO_EMPTY)];
$left = $way === 'on' ? $names : DB::table('extensions')->where('enabled', true)->pluck('identifier')->reject(fn ($id): bool => in_array($id, $names, true))->values()->all();
$done = [];
// What others need goes last, or comes first: round after round, until a round changes nothing.
do {
    $before = count($left);
    foreach ($left as $n => $id) {
        if ($kernel->handle(new ArrayInput(['command' => $way === 'on' ? 'p:extension:enable' : 'p:extension:disable', 'id' => $id]), new NullOutput()) === 0) {
            $done[] = $id;
            unset($left[$n]);
        }
    }
} while ($left && count($left) < $before);
echo implode(' ', $done), "\n";
if ($left) {
    fwrite(STDERR, "could not be switched $way: ".implode(' ', $left)."\n");
}
