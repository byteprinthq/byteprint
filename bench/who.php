<?php

// Asks every address of the Byteprint section as an administrator, as another person and as nobody. One line each: the three answers, then the address.
use Illuminate\Contracts\Http\Kernel;
use Illuminate\Http\Request;
use Pterodactyl\Models\User;

require '/app/vendor/autoload.php';
$app = require '/app/bootstrap/app.php';
$kernel = $app->make(Kernel::class);
$kernel->bootstrap();

$ask = function (?User $user, string $path) use ($app, $kernel): int {
    $request = Request::create('/api/admin/extensions/byteprint/'.$path, server: ['HTTP_ACCEPT' => 'application/json']);
    $app->instance('request', $request);
    $app['auth']->forgetGuards();
    if ($user) {
        $app['auth']->guard('web')->setUser($user);
    }

    return $kernel->handle($request)->getStatusCode();
};
$owner = User::query()->where('root_admin', true)->firstOrFail();
$person = $owner->replicate();
$person->root_admin = false;
$person->id = 999999;
// The last ones try to leave the folder of an extension.
foreach (['notes', 'icons', 'one/byteprint', 'one/nobody', 'picture/nobody/icon', 'one/..%2F..%2F.env', 'picture/byteprint/..%2Fextension', 'picture/..%2F..%2Fpublic/icon', 'picture/byteprint/page%00'] as $path) {
    echo $ask($owner, $path), ' ', $ask($person, $path), ' ', $ask(null, $path), ' ', $path, "\n";
}
