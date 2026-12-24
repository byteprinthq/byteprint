<?php

// Asks the Byteprint section for its notes as an administrator, as another person and as nobody.
use Illuminate\Contracts\Http\Kernel;
use Illuminate\Http\Request;
use Pterodactyl\Models\User;

require '/app/vendor/autoload.php';
$app = require '/app/bootstrap/app.php';
$kernel = $app->make(Kernel::class);
$kernel->bootstrap();

$ask = function (?User $user) use ($app, $kernel): int {
    $request = Request::create('/api/admin/extensions/byteprint/notes', server: ['HTTP_ACCEPT' => 'application/json']);
    $app->instance('request', $request);
    $app['auth']->forgetGuards();
    if ($user) {
        $app['auth']->guard('web')->setUser($user);
    }

    return $kernel->handle($request)->getStatusCode();
};
$person = User::query()->where('root_admin', true)->firstOrFail()->replicate();
$person->root_admin = false;
$person->id = 999999;
echo $ask(User::query()->where('root_admin', true)->first()), ' ', $ask($person), ' ', $ask(null);
