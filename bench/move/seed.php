<?php

/* Made-up data for a 1.x panel. php seed.php <panel root> <kind> data|doubles|addon|addon-migrate|big <MB>|marks */

use Illuminate\Support\Str;
use Illuminate\Support\Carbon;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Crypt;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\Notification;
use Pterodactyl\Models\ApiKey;
use Pterodactyl\Models\Egg;
use Pterodactyl\Models\Mount;
use Pterodactyl\Models\Server;
use Pterodactyl\Models\Subuser;

[, $root, $kind, $step] = $argv;
chdir($root);
require $root . '/vendor/autoload.php';
$app = require $root . '/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
$keys = '/tmp/mv-keys.json';
$kept = '/var/tmp/mv-keys.json';

if ($step === 'doubles') {
    $row = (array) DB::table('subusers')->orderBy('id')->first();
    if (DB::table('subusers')->where('server_id', $row['server_id'])->where('user_id', $row['user_id'])->count() < 2) {
        unset($row['id']);
        DB::table('subusers')->insert($row);
    }
    exit;
}

if ($step === 'addon') {
    // An old add-on: a changed view, a controller and its route, two tables with names that 2.x uses, a migration.
    $view = 'resources/views/templates/base/core.blade.php';
    if (!str_contains(file_get_contents($view), 'mv-addon')) {
        file_put_contents($view, "\n{{-- mv-addon: changed by an old add-on --}}\n", FILE_APPEND);
        file_put_contents('app/Http/Controllers/Admin/MvAddonController.php', "<?php\n\nnamespace Pterodactyl\\Http\\Controllers\\Admin;\n\nuse Pterodactyl\\Http\\Controllers\\Controller;\n\nclass MvAddonController extends Controller\n{\n    public function index(): array\n    {\n        return ['addon' => 'mv'];\n    }\n}\n");
        file_put_contents('routes/admin.php', "\nRoute::get('/mv-addon', [\\Pterodactyl\\Http\\Controllers\\Admin\\MvAddonController::class, 'index']);\n", FILE_APPEND);
        file_put_contents('database/migrations/2023_06_01_000000_create_mv_addon_tables.php', <<<'PHP'
<?php

use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Database\Migrations\Migration;

return new class () extends Migration {
    public function up(): void
    {
        Schema::create('extensions', function (Blueprint $table) {
            $table->increments('id');
            $table->string('name');
            $table->boolean('enabled');
        });
        Schema::create('tags', function (Blueprint $table) {
            $table->increments('id');
            $table->string('label');
        });
        DB::table('extensions')->insert(['name' => 'old-addon', 'enabled' => true]);
        DB::table('tags')->insert([['label' => 'vip'], ['label' => 'test']]);
    }

    public function down(): void
    {
        Schema::dropIfExists('extensions');
        Schema::dropIfExists('tags');
    }
};
PHP);
        foreach (['app/Http/Controllers/Admin/MvAddonController.php', 'database/migrations/2023_06_01_000000_create_mv_addon_tables.php'] as $file) {
            chown($file, fileowner('artisan'));
            chgrp($file, filegroup('artisan'));
        }
    }
    exit;
}

if ($step === 'addon-migrate') {
    Artisan::call('migrate', ['--force' => true, '--path' => 'database/migrations/2023_06_01_000000_create_mv_addon_tables.php']);
    exit;
}

if ($step === 'big') {
    // About 4 KB a row. Times stay within 20 days, so that the panel's own pruning (90 days) leaves them.
    $rows = (int) $argv[4] * 256;
    for ($done = 0; $done < $rows; $done += 20000) {
        $n = min(20000, $rows - $done);
        DB::statement("INSERT INTO activity_logs (event, ip, properties, timestamp) SELECT 'server:console.command', '10.66.0.9', CONCAT('{\"command\":\"', REPEAT(MD5(seq + $done), 125), '\"}'), NOW() - INTERVAL (seq % 1700000) SECOND FROM seq_1_to_$n");
    }
    exit;
}

if ($step === 'marks') {
    // Highest ids now: facts count up to here, so that rows the new panel adds itself do not count.
    $data = json_decode(file_get_contents($keys), true);
    foreach (['eggs', 'egg_variables', 'activity_logs', 'activity_log_subjects', 'failed_jobs'] as $table) {
        $data['marks'][$table] = (int) DB::table($table)->max('id');
    }
    file_put_contents($keys, json_encode($data));
    exit;
}

// ---- data -----------------------------------------------------------------------------------------------------

touch($keys);
chmod($keys, 0600);
if (Server::query()->exists()) {
    // Seeded before: the switches only need the keys again.
    if (!is_file($kept)) {
        fwrite(STDERR, "This panel has servers, but not from this seed.\n");
        exit(1);
    }
    copy($kept, $keys);
    exit;
}

Notification::fake();
$password = getenv('MV_USER_PASSWORD');
$docker = $kind === 'docker';
$make = fn (string $class) => $app->make($class);

$locations = [];
foreach ([['fra', 'Frankfurt'], ['sto', 'Stockholm']] as [$short, $long]) {
    $locations[] = $make(Pterodactyl\Services\Locations\LocationCreationService::class)->handle(['short' => $short, 'long' => $long]);
}

$nodes = [];
foreach ([8080, 8081] as $i => $port) {
    $nodes[] = $make(Pterodactyl\Services\Nodes\NodeCreationService::class)->handle([
        'name' => 'node-' . ($i + 1), 'description' => 'Made-up node', 'location_id' => $locations[$i]->id, 'public' => true,
        'fqdn' => $docker ? 'wings' : '127.0.0.1', 'scheme' => 'http', 'behind_proxy' => false, 'maintenance_mode' => false,
        'memory' => 32768, 'memory_overallocate' => 0, 'disk' => 500000, 'disk_overallocate' => 0, 'upload_size' => 100,
        'daemonListen' => $port, 'daemonSFTP' => 2022, 'daemonBase' => '/var/lib/pterodactyl/volumes',
    ]);
}
foreach ($nodes as $i => $node) {
    $make(Pterodactyl\Services\Allocations\AssignmentService::class)->handle($node, [
        'allocation_ip' => '10.66.0.' . ($i + 1), 'allocation_ports' => ['25560-25589'],
    ]);
}

$people = ['admin', 'ada', 'bruno', 'chiara', 'dmitri', 'elif', 'farid', 'greta', 'hana', 'ivo', 'june', 'kenji'];
$users = [];
foreach ($people as $i => $name) {
    $users[$name] = $make(Pterodactyl\Services\Users\UserCreationService::class)->handle([
        'username' => $name, 'email' => "$name@example.com", 'name_first' => ucfirst($name), 'name_last' => 'Example',
        'password' => $password, 'root_admin' => $i === 0, 'language' => 'en',
    ]);
}
$totp = substr(str_shuffle(str_repeat('ABCDEFGHIJKLMNOPQRSTUVWXYZ234567', 4)), 0, 32);
$users['admin']->forceFill(['use_totp' => true, 'totp_secret' => Crypt::encrypt($totp), 'totp_authenticated_at' => now()])->save();
foreach (['admin', 'ada', 'bruno'] as $name) {
    $blob = pack('N', 11) . 'ssh-ed25519' . pack('N', 32) . random_bytes(32);
    DB::table('user_ssh_keys')->insert([
        'user_id' => $users[$name]->id, 'name' => "$name laptop", 'public_key' => 'ssh-ed25519 ' . base64_encode($blob),
        'fingerprint' => 'SHA256:' . rtrim(base64_encode(hash('sha256', $blob, true)), '='), 'created_at' => now(), 'updated_at' => now(),
    ]);
}

// Two own nests: one with one egg, one with three.
$custom = [];
foreach (['Moonforge Lab' => ['Echo Bot'], 'Paper Harbor' => ['Harbor Web', 'Harbor Queue', 'Harbor Cache']] as $nestName => $names) {
    $nest = $make(Pterodactyl\Services\Nests\NestCreationService::class)->handle(['name' => $nestName, 'description' => 'Own eggs'], 'eggs@example.com');
    foreach ($names as $eggName) {
        $egg = $make(Pterodactyl\Services\Eggs\EggCreationService::class)->handle([
            'nest_id' => $nest->id, 'name' => $eggName, 'description' => 'Made-up egg',
            'docker_images' => ['Debian' => 'ghcr.io/pterodactyl/yolks:debian'], 'startup' => './run --port {{SERVER_PORT}}',
            'config_from' => null, 'config_stop' => '^C', 'config_startup' => '{"done":"ready"}', 'config_logs' => '{}', 'config_files' => '{}',
        ]);
        $make(Pterodactyl\Services\Eggs\Variables\VariableCreationService::class)->handle($egg->id, [
            'name' => 'Greeting', 'description' => 'What it says', 'env_variable' => 'GREETING', 'default_value' => 'hello',
            'options' => ['user_viewable', 'user_editable'], 'rules' => 'required|string|max:64',
        ]);
        $custom[] = $egg->id;
    }
}
$stock = fn (string $name) => Egg::query()->where('name', 'like', $name . '%')->orderBy('id')->firstOrFail()->id;
$eggs = [$stock('Paper'), $stock('Rust'), $stock('Teamspeak'), $custom[0], $custom[1], $custom[2], $custom[3], $stock('Vanilla'), $stock('Paper'), $custom[0]];

$servers = [];
$owners = ['ada', 'bruno', 'chiara', 'dmitri', 'elif', 'ada', 'farid', 'greta', 'hana', 'admin'];
foreach ($eggs as $i => $eggId) {
    $egg = Egg::query()->with('variables')->findOrFail($eggId);
    $env = [];
    foreach ($egg->variables as $variable) {
        $rules = is_array($variable->rules) ? implode('|', $variable->rules) : (string) $variable->rules;
        $value = (string) $variable->default_value;
        $env[$variable->env_variable] = $value === '' && str_contains($rules, 'required') ? 'example' : $value;
    }
    $node = $nodes[$i % 2];
    $free = DB::table('allocations')->where('node_id', $node->id)->whereNull('server_id')->orderBy('id')->limit(2)->pluck('id');
    $images = array_values((array) $egg->docker_images);
    $servers[] = $make(Pterodactyl\Services\Servers\ServerCreationService::class)->handle([
        'name' => 'server-' . ($i + 1) . ' ' . $egg->name, 'description' => 'Made-up server', 'owner_id' => $users[$owners[$i]]->id,
        'egg_id' => $egg->id, 'node_id' => $node->id, 'allocation_id' => $free[0], 'allocation_additional' => [$free[1]],
        'environment' => $env, 'memory' => 1024 * (1 + $i % 4), 'swap' => 0, 'disk' => 10240, 'io' => 500, 'cpu' => 100,
        'startup' => $egg->startup, 'image' => $images[0], 'database_limit' => 3, 'allocation_limit' => 5, 'backup_limit' => 5,
    ]);
}
DB::table('servers')->update(['status' => null, 'installed_at' => now()]);
DB::table('servers')->where('id', $servers[6]->id)->update(['status' => 'suspended']);

$perms = ['websocket.connect', 'control.console', 'control.start', 'control.stop', 'file.read', 'backup.read'];
foreach ([[0, 'bruno'], [0, 'chiara'], [1, 'ada'], [2, 'ivo'], [3, 'june'], [3, 'kenji'], [5, 'bruno'], [9, 'ada']] as [$s, $name]) {
    Subuser::query()->create(['user_id' => $users[$name]->id, 'server_id' => $servers[$s]->id, 'permissions' => $perms]);
}

foreach (range(0, 5) as $i) {
    $schedule = DB::table('schedules')->insertGetId([
        'server_id' => $servers[$i]->id, 'name' => "nightly-$i", 'cron_day_of_week' => '*', 'cron_month' => '*', 'cron_day_of_month' => '*',
        'cron_hour' => (string) ($i % 24), 'cron_minute' => '30', 'is_active' => true, 'is_processing' => false, 'only_when_online' => (bool) ($i % 2),
        // Far ahead: the panel's cron must not run them while a test counts.
        'next_run_at' => now()->addDays(300), 'created_at' => now(), 'updated_at' => now(),
    ]);
    foreach ([['command', 'say restart in 5 minutes'], ['power', 'restart']] as $n => [$action, $payload]) {
        DB::table('tasks')->insert([
            'schedule_id' => $schedule, 'sequence_id' => $n + 1, 'action' => $action, 'payload' => $payload, 'time_offset' => $n * 60,
            'is_queued' => false, 'continue_on_failure' => false, 'created_at' => now(), 'updated_at' => now(),
        ]);
    }
}

foreach (range(0, 9) as $i) {
    DB::table('backups')->insert([
        'server_id' => $servers[$i % 4]->id, 'uuid' => (string) Str::uuid(), 'upload_id' => $i % 3 === 2 ? Str::random(40) : null,
        'is_successful' => true, 'is_locked' => $i === 0, 'name' => "backup-$i", 'ignored_files' => '[]', 'disk' => $i % 3 === 2 ? 's3' : 'wings',
        'checksum' => 'sha1:' . sha1("backup-$i"), 'bytes' => 1048576 * ($i + 1), 'completed_at' => now()->subDays($i), 'created_at' => now()->subDays($i), 'updated_at' => now()->subDays($i),
    ]);
}

// A database host that is really there, so that the panel makes the databases itself.
$host = $make(Pterodactyl\Services\Databases\Hosts\HostCreationService::class)->handle([
    'name' => 'db-1', 'host' => $docker ? 'database' : '127.0.0.1', 'port' => 3306,
    'username' => $docker ? 'root' : 'mvhost', 'password' => getenv('MV_HOST_PASSWORD'), 'node_id' => null,
]);
foreach ([0, 1, 3] as $i) {
    $make(Pterodactyl\Services\Databases\DatabaseManagementService::class)->create($servers[$i], [
        'database' => "s{$servers[$i]->id}_game", 'remote' => '%', 'database_host_id' => $host->id, 'max_connections' => 0,
    ]);
}

$creation = $make(Pterodactyl\Services\Api\KeyCreationService::class);
$plain = fn (ApiKey $key) => $key->identifier . Crypt::decrypt($key->token);
$rights = [];
foreach (['r_servers', 'r_nodes', 'r_allocations', 'r_users', 'r_locations', 'r_nests', 'r_eggs', 'r_database_hosts', 'r_server_databases'] as $right) {
    $rights[$right] = 3;
}
$appKey = $creation->setKeyType(ApiKey::TYPE_APPLICATION)->handle(['user_id' => $users['admin']->id, 'memo' => 'billing'], $rights);
$clientKey = $creation->setKeyType(ApiKey::TYPE_ACCOUNT)->handle(['user_id' => $users['ada']->id, 'memo' => 'my script']);
$creation->setKeyType(ApiKey::TYPE_ACCOUNT)->handle(['user_id' => $users['admin']->id, 'memo' => 'status page', 'allowed_ips' => []]);

$settings = $make(Pterodactyl\Contracts\Repository\SettingsRepositoryInterface::class);
foreach ([
    'app:name' => 'Moonforge Panel', 'mail:mailers:smtp:host' => 'smtp.mv.invalid', 'mail:mailers:smtp:port' => '587',
    'mail:mailers:smtp:encryption' => 'tls', 'mail:mailers:smtp:username' => 'panel@example.com',
    'mail:mailers:smtp:password' => Crypt::encrypt(Str::random(24)), 'mail:from:address' => 'panel@example.com', 'mail:from:name' => 'Moonforge',
    // Stored but off, so that signing in by hand still works.
    'recaptcha:enabled' => 'false', 'recaptcha:secret_key' => Str::random(40), 'recaptcha:website_key' => Str::random(40),
] as $key => $value) {
    $settings->set("settings::$key", $value);
}

foreach (['maps' => [true, false], 'shared-plugins' => [false, true]] as $name => [$readOnly, $userMountable]) {
    $mount = (new Mount())->forceFill([
        'uuid' => (string) Str::uuid(), 'name' => $name, 'description' => 'Made-up mount', 'source' => "/srv/mounts/$name",
        'target' => "/mnt/$name", 'read_only' => $readOnly, 'user_mountable' => $userMountable,
    ]);
    $mount->saveOrFail();
    DB::table('egg_mount')->insert(['egg_id' => $eggs[0], 'mount_id' => $mount->id]);
    DB::table('mount_node')->insert(['node_id' => $nodes[0]->id, 'mount_id' => $mount->id]);
    DB::table('mount_server')->insert(['server_id' => $servers[0]->id, 'mount_id' => $mount->id]);
}

foreach (range(1, 200) as $i) {
    $id = DB::table('activity_logs')->insertGetId([
        'event' => ['server:power.start', 'server:console.command', 'auth:success'][$i % 3], 'ip' => '10.66.0.' . (10 + $i % 50),
        'actor_type' => 'user', 'actor_id' => $users[$people[$i % 12]]->id, 'properties' => json_encode(['n' => $i]), 'timestamp' => Carbon::now()->subMinutes($i * 90),
    ]);
    DB::table('activity_log_subjects')->insert(['activity_log_id' => $id, 'subject_type' => 'server', 'subject_id' => $servers[$i % 10]->id]);
}
foreach (range(1, 20) as $i) {
    DB::table('audit_logs')->insert([
        'uuid' => (string) Str::uuid(), 'is_system' => false, 'user_id' => $users['admin']->id, 'server_id' => $servers[$i % 10]->id,
        'action' => 'server:settings', 'device' => '{"ip_address":"10.66.0.5"}', 'metadata' => '{}', 'created_at' => now()->subDays($i),
    ]);
}
foreach (range(1, 5) as $i) {
    DB::table('failed_jobs')->insert([
        'uuid' => (string) Str::uuid(), 'connection' => 'redis', 'queue' => 'standard', 'payload' => json_encode(['displayName' => "MadeUpJob$i"]),
        'exception' => 'RuntimeException: made up', 'failed_at' => now()->subDays($i),
    ]);
}

file_put_contents($keys, json_encode([
    'user' => 'ada@example.com', 'password' => $password, 'server' => $servers[0]->uuidShort,
    'client_key' => $plain($clientKey), 'application_key' => $plain($appKey),
]));
copy($keys, $kept);
chmod($kept, 0600);
