#!/bin/bash
set -e
cd /var/www/pterodactyl
mkdir -p /run/mysqld && chown mysql: /run/mysqld
mariadbd --user=mysql >/tmp/db.log 2>&1 &
redis-server --daemonize yes >/dev/null
for _ in $(seq 60); do mariadb -e 'select 1' >/dev/null 2>&1 && break; sleep 1; done
pw=$(head -c 24 /dev/urandom | base64 | tr -dc 'a-zA-Z0-9')
mariadb -e "CREATE DATABASE panel; CREATE USER 'pterodactyl'@'127.0.0.1' IDENTIFIED BY '$pw'; GRANT ALL ON panel.* TO 'pterodactyl'@'127.0.0.1';"
DB_PASSWORD=$pw bash /opt/mv/setup.sh env
php artisan key:generate --force -q
php artisan migrate --seed --force -q
unzip -oq /tmp/blueprint.zip -d .
export NODE_OPTIONS=--max-old-space-size=2048
yarn install --network-timeout 600000 --silent
chmod +x blueprint.sh
yes | bash blueprint.sh
ext=$(sed -n 's/^ *identifier: *"\(.*\)".*/\1/p' /tmp/extension/conf.yml)
(cd /tmp/extension && zip -qr "/var/www/pterodactyl/$ext.blueprint" .)
yes | blueprint -install "$ext"
test -d ".blueprint/extensions/$ext"
echo "$ext" > /opt/mv/blueprint
mariadb-dump panel > /opt/mv/blueprint.sql
mariadb -e "DROP DATABASE panel; DROP USER 'pterodactyl'@'127.0.0.1';"
mariadb-admin shutdown
redis-cli shutdown nosave || true
# The cached config holds the password of the build.
rm -f /var/www/pterodactyl/bootstrap/cache/config.php
rm -rf /var/www/pterodactyl/.env /tmp/extension /tmp/blueprint.zip /tmp/db.log /usr/local/share/.cache
rm -f "/var/www/pterodactyl/${ext:?}.blueprint"
chown -R www-data:www-data /var/www/pterodactyl
