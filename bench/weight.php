<?php

// The memory and the queries of one page for a signed in person.
use Illuminate\Contracts\Http\Kernel;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;
use Pterodactyl\Models\User;

require '/app/vendor/autoload.php';
$app = require '/app/bootstrap/app.php';
$kernel = $app->make(Kernel::class);
$kernel->bootstrap();
$request = Request::create('/', server: ['HTTP_ACCEPT' => 'text/html']);
$app->instance('request', $request);
$app['auth']->guard('web')->setUser(User::query()->where('root_admin', true)->firstOrFail());
$asked = 0;
DB::listen(function () use (&$asked): void { $asked++; });
$kernel->handle($request);
echo 'php_mb ', round(memory_get_peak_usage(true) / 1048576), "\n", 'queries ', $asked, "\n";
