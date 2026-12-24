#!/usr/bin/env bash
# Start a test panel (safe to run again). A second one: BENCH=byteprint-bench2 PORT=58201 ./up.sh
set -euo pipefail
cd "$(dirname "$0")"
docker compose up -d --wait
docker compose exec -T panel php artisan migrate --seed --force
docker compose exec -T panel php artisan p:user:make --email=admin@example.test --username=admin \
  --name-first=Bench --name-last=Admin --password=BenchAdmin2026 --admin=1 >/dev/null 2>&1 || true
python make_extensions.py
docker compose cp seed.php panel:/tmp/seed.php
docker compose exec -T panel sh -c 'php /tmp/seed.php'
docker compose cp extensions panel:/tmp/ext
curl -s -o /dev/null -w 'panel answers: %{http_code}\n' "http://localhost:${PORT:-58200}/"
