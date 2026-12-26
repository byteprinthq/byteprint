<?php

/* One JSON of what must survive a move. Only tables and columns that 1.x and 2.x share. Keys come on stdin. */

use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Hash;
use Illuminate\Support\Facades\Crypt;

$root = $argv[1];
$keys = json_decode(stream_get_contents(STDIN), true);
chdir($root);
require $root . '/vendor/autoload.php';
$app = require $root . '/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
$marks = $keys['marks'];

$counts = [];
foreach (['users', 'servers', 'nodes', 'locations', 'allocations', 'server_variables', 'schedules', 'tasks', 'backups', 'database_hosts',
    'databases', 'api_keys', 'mounts', 'egg_mount', 'mount_node', 'mount_server', 'audit_logs', 'user_ssh_keys'] as $table) {
    $counts[$table] = DB::table($table)->count();
}
foreach ($marks as $table => $max) {
    $counts[$table] = DB::table($table)->where('id', '<=', $max)->count();
}
// Pairs, not rows: 2.x keeps one row for a person and a server.
$counts['subuser_pairs'] = DB::table('subusers')->distinct()->count(DB::raw('CONCAT(server_id, ":", user_id)'));
$counts['allocations_assigned'] = DB::table('allocations')->whereNotNull('server_id')->count();
ksort($counts);

// Hashes only. "UNREADABLE" means: the key that encrypted it is gone.
$open = function (?string $value): string {
    try {
        return hash('sha256', (string) Crypt::decrypt($value));
    } catch (Throwable) {
        try {
            return hash('sha256', Crypt::decryptString($value));
        } catch (Throwable) {
            return 'UNREADABLE';
        }
    }
};
$secret = fn (string $table, string $column) => DB::table($table)->whereNotNull($column)->orderBy('id')->pluck($column, 'id')->map($open)->all();
$setting = fn (string $key) => DB::table('settings')->where('key', "settings::$key")->value('value');
$secrets = [
    'totp' => $secret('users', 'totp_secret'), 'node_tokens' => $secret('nodes', 'daemon_token'), 'database_hosts' => $secret('database_hosts', 'password'),
    'databases' => $secret('databases', 'password'), 'api_keys' => $secret('api_keys', 'token'),
    'mail_password' => $open($setting('mail:mailers:smtp:password')), 'recaptcha' => hash('sha256', (string) $setting('recaptcha:secret_key')),
    'app_key' => hash('sha256', (string) config('app.key')), 'hashids_salt' => hash('sha256', (string) config('hashids.salt')),
];

$user = DB::table('users')->where('email', $keys['user'])->first();
$admin = DB::table('users')->where('username', 'admin')->first();
$login = [
    'password_ok' => $user !== null && Hash::check($keys['password'], $user->password),
    'totp_on' => (bool) ($admin->use_totp ?? false),
    'totp_secret_readable' => $admin !== null && $open($admin->totp_secret) !== 'UNREADABLE',
];

// Asked through the web server of the panel, as a script of a customer would.
$get = function (string $path, string $key): array {
    $curl = curl_init('http://127.0.0.1' . $path);
    curl_setopt_array($curl, [CURLOPT_RETURNTRANSFER => true, CURLOPT_TIMEOUT => 60,
        CURLOPT_HTTPHEADER => ['Authorization: Bearer ' . $key, 'Accept: application/vnd.pterodactyl.v1+json']]);
    $body = curl_exec($curl);

    return [curl_getinfo($curl, CURLINFO_RESPONSE_CODE), json_decode((string) $body, true)];
};
$pick = function (array $from, array $fields): array {
    $out = [];
    foreach ($fields as $field) {
        $out[$field] = $from[$field] ?? null;
    }
    foreach (['limits' => ['memory', 'swap', 'disk', 'io', 'cpu'], 'feature_limits' => ['databases', 'allocations', 'backups']] as $group => $names) {
        foreach ($names as $name) {
            $out[$group][$name] = $from[$group][$name] ?? null;
        }
    }

    return $out;
};
[$code, $body] = $get('/api/client/servers/' . $keys['server'], $keys['client_key']);
$client = ['status' => $code, 'server' => $code === 200 ? $pick($body['attributes'], ['uuid', 'name', 'node', 'docker_image', 'is_suspended', 'server_owner']) : null];
[$code, $body] = $get('/api/application/servers?per_page=100', $keys['application_key']);
$list = [];
foreach ($code === 200 ? $body['data'] : [] as $item) {
    $list[] = $pick($item['attributes'], ['id', 'uuid', 'name', 'suspended', 'user', 'node', 'allocation', 'egg']);
}
usort($list, fn ($a, $b) => $a['id'] <=> $b['id']);

echo json_encode(['counts' => $counts, 'secrets' => $secrets, 'login' => $login, 'client_api' => $client,
    'application_api' => ['status' => $code, 'servers' => $list]], JSON_PRETTY_PRINT), "\n";
