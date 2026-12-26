<?php
// Pretends to be Wings: says its version and accepts what the panel sends. No game server exists behind it.
header('Content-Type: application/json');
if (empty($_SERVER['HTTP_AUTHORIZATION'])) { http_response_code(401); echo '{"error":"no token"}'; return true; }
$path = parse_url($_SERVER['REQUEST_URI'], PHP_URL_PATH);
if ($path === '/api/system') {
    $old = $_SERVER['SERVER_PORT'] === '8081';
    echo json_encode(['version' => $old ? '1.11.13' : '1.13.6', 'architecture' => 'amd64', 'cpu_count' => 8, 'kernel_version' => '6.8.0', 'os' => 'linux']);
} elseif ($_SERVER['REQUEST_METHOD'] === 'GET') {
    echo '[]';
} else {
    http_response_code(204);
}
return true;
