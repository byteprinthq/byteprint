<?php

// Sends requests to the panel from inside, as an administrator or as nobody. Input: [[who, method, path, values], …]
use Illuminate\Contracts\Http\Kernel;
use Illuminate\Http\Request;
use Pterodactyl\Models\User;

$asks = json_decode((string) getenv('ASKS'), true);
require '/app/vendor/autoload.php';
$app = require '/app/bootstrap/app.php';
$kernel = $app->make(Kernel::class);
$kernel->bootstrap();
$session = $app['session']->driver();
$session->start();
$answers = [];
foreach ($asks as [$who, $method, $path, $values]) {
    $request = Request::create($path, $method, $values, server: ['HTTP_ACCEPT' => 'application/json']);
    $request->setLaravelSession($session);
    $app->instance('request', $request);
    $app['auth']->forgetGuards();
    if ($who === 'admin') {
        $app['auth']->guard('web')->setUser(User::query()->where('root_admin', true)->firstOrFail());
    }
    $answer = $kernel->handle($request);
    ob_start();
    $answer->sendContent();
    $answers[] = [$answer->getStatusCode(), (string) ob_get_clean(), $answer->headers->get('content-type')];
}
echo "\nANSWERS", json_encode($answers);
