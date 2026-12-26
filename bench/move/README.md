# Throw-away 1.x panels for trying `byp move`

Git Bash (or Linux) with Docker. One kind runs at a time, 2 GB at most; `up.sh` takes the others down first.
    bash up.sh native-nginx [1.15.3|1.12.4|1.11.11] [--blueprint]
    bash up.sh native-apache [version]
    bash up.sh docker                  # ghcr.io/pterodactyl/panel:v1.15.3 and the official compose file
    bash seed.sh <kind> [--doubles] [--addon] [--big <MB>]     # switches may also be run later
    bash facts.sh <kind> > before.json  # again after the move, then compare: the two must be equal
    bash down.sh <kind>                 # containers, database volume and made-up secrets gone

| kind | address | panel | container |
|---|---|---|---|
| native-nginx | http://127.0.0.1:58300 | /var/www/pterodactyl | byteprint-mv-nginx |
| native-apache | http://127.0.0.1:58301 | /var/www/pterodactyl | byteprint-mv-apache |
| docker | http://127.0.0.1:58302 | .state/docker (var, nginx, certs, logs), docker/compose.yml | byteprint-mv-docker-panel-1 |

Run the tool inside a native container (`docker cp`, `docker exec`). Passwords and keys are made anew at each
`up` and lie in `.state/<kind>/` (not in git): `env` has USER_PASSWORD (users admin, ada, bruno ...),
`keys.json` one client and one application key. Docker project: `byteprint-mv-docker` (env file `.state/docker/env`).
Times here: first `up` builds images (base 1 min, each version 1 to 2 min, Blueprint about 9 min); later
`up` 13 to 22 s (Blueprint 16 s), `seed.sh` 7 s. Images stay; remove `byteprint-mv-*` images to rebuild.

Seed: 2 locations, 2 nodes, 60 allocations, 12 users (admin with 2FA), SSH keys, 10 servers on 6+ eggs (own nests
with 1 and 3 eggs), subusers, schedules and tasks, backup rows (wings, s3), a real database host with 3
databases, API keys, mail and reCAPTCHA settings (reCAPTCHA off), mounts, activity, audit and failed jobs.
`--doubles` one subuser twice; `--addon` changed view, extra controller and route, tables `tags` and
`extensions`, a foreign migration; `--big 2000` grows activity_logs by about that many MB.

`facts.sh`: row counts, hashes of decrypted secrets, a password check, and the client and application API. It
counts subuser pairs (not rows) and nests not at all, and counts eggs and logs only up to the ids of the seed.
It gives the same JSON on 2.0.0 (tried: image tag swapped, then `php artisan migrate --force`, which the
image did not run by itself).

Pretended: no real Wings (a small stand-in answers on 8080 as 1.13.6 and on 8081 as 1.11.13, so node 2 is "too
old"; no game server, no backup file exists); `systemctl` is a stand-in that reads the unit files (no journalctl);
no TLS; nodes, mail host and IPs are made up; telemetry off. php8.3-intl is in
the image, unlike in the 1.x guide: `phpdismod intl` in the container takes it away, to try what a real 1.x machine often lacks.
Docker differs from the official file in: fixed image versions, one port on 127.0.0.1, folders in `.state`,
database in a named volume, no fixed subnet, memory limits, the extra `wings` service.
`--blueprint`: Blueprint beta-2026-08 and the extension in `upstream/v1/todolistannounce` (or
BLUEPRINT_EXTENSION=<folder>), built once into the image; Node 22 comes from the image `node:22-alpine`.
