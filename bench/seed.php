<?php
// One node and one server without a daemon, so server pages can be opened in the test panel.
require '/app/vendor/autoload.php';
$app = require '/app/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;
use Illuminate\Support\Str;
if (DB::table('servers')->exists()) { exit(0); }
$now = now();
$location = DB::table('locations')->insertGetId(['short' => 'bench', 'long' => 'Bench', 'created_at' => $now, 'updated_at' => $now]);
$node = Pterodactyl\Models\Node::query()->forceCreate(['uuid' => (string) Str::uuid(), 'public' => true, 'name' => 'Bench', 'location_id' => $location, 'fqdn' => '127.0.0.1', 'scheme' => 'http',
    'memory' => 4096, 'memory_overallocate' => 0, 'disk' => 10000, 'disk_overallocate' => 0, 'upload_size' => 100, 'daemon_token_id' => Str::random(16), 'daemon_token' => encrypt(Str::random(64)),
    'daemonListen' => 8080, 'daemonSFTP' => 2022, 'daemonBase' => '/var/lib/pterodactyl/volumes'])->id;
$allocation = DB::table('allocations')->insertGetId(['node_id' => $node, 'ip' => '127.0.0.1', 'port' => 25565, 'created_at' => $now, 'updated_at' => $now]);
$egg = DB::table('eggs')->first();
$uuid = (string) Str::uuid();
$columns = Schema::getColumnListing('servers');
$row = array_intersect_key(['uuid' => $uuid, 'uuidShort' => substr($uuid, 0, 8), 'node_id' => $node, 'name' => 'Survival', 'description' => 'Test server', 'owner_id' => 1, 'memory' => 2048, 'swap' => 0,
    'disk' => 5000, 'io' => 500, 'cpu' => 0, 'allocation_id' => $allocation, 'nest_id' => $egg->nest_id ?? null, 'egg_id' => $egg->id, 'startup' => 'java', 'image' => 'bench', 'skip_scripts' => 1,
    'database_limit' => 0, 'allocation_limit' => 0, 'backup_limit' => 0, 'installed_at' => $now, 'created_at' => $now, 'updated_at' => $now], array_flip($columns));
$server = DB::table('servers')->insertGetId($row);
DB::table('allocations')->where('id', $allocation)->update(['server_id' => $server]);
echo "server {$row['uuidShort']}\n";
