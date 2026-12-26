#!/bin/bash
# The steps of the official 1.x guide. 'setup.sh env' writes only .env (DB_PASSWORD, APP_URL from the environment).
set -e
trap 'echo "setup.sh: line $LINENO failed" >&2' ERR
cd /var/www/pterodactyl
env_set() { grep -q "^$1=" .env && sed -i "s|^$1=.*|$1=$2|" .env || echo "$1=$2" >> .env; }
write_env() {
  cp .env.example .env
  env_set APP_URL "${APP_URL:-http://127.0.0.1}"; env_set APP_ENVIRONMENT_ONLY false
  env_set APP_TIMEZONE UTC; env_set DB_HOST 127.0.0.1; env_set DB_PASSWORD "$DB_PASSWORD"
  env_set CACHE_DRIVER redis; env_set SESSION_DRIVER redis; env_set QUEUE_CONNECTION redis
  env_set PTERODACTYL_TELEMETRY_ENABLED false
  env_set HASHIDS_SALT "$(head -c 40 /dev/urandom | base64 | tr -dc 'a-zA-Z0-9' | head -c 20)"
  # The panel does not start without any key, not even to make one; key:generate below replaces this one.
  env_set APP_KEY "base64:$(head -c 32 /dev/urandom | base64)"
}
[ "$1" = env ] && { write_env; exit; }
web=$1
for u in mariadb redis-server; do systemctl enable --now "$u"; done
for _ in $(seq 60); do mariadb -e 'select 1' >/dev/null 2>&1 && break; sleep 0.5; done
mariadb <<SQL
CREATE DATABASE panel;
CREATE USER 'pterodactyl'@'127.0.0.1' IDENTIFIED BY '$DB_PASSWORD';
GRANT ALL PRIVILEGES ON panel.* TO 'pterodactyl'@'127.0.0.1' WITH GRANT OPTION;
CREATE USER 'mvhost'@'127.0.0.1' IDENTIFIED BY '$HOST_PASSWORD';
GRANT ALL PRIVILEGES ON *.* TO 'mvhost'@'127.0.0.1' WITH GRANT OPTION;
SQL
write_env
# Blueprint asks the settings table whenever the panel starts, so its dump has to be there first.
if [ -f /opt/mv/blueprint.sql ]; then
  mariadb panel < /opt/mv/blueprint.sql
  # A throw-away panel does not report to anybody.
  mariadb panel -e "UPDATE settings SET value = 'b:0;' WHERE \`key\` = 'blueprint::flags:telemetry_enabled'"
fi
php artisan key:generate --force -q
php artisan migrate --seed --force -q
# Only what has another owner: touching every file of an image layer copies it, minutes with node_modules.
find /var/www/pterodactyl ! -user www-data -exec chown -h www-data:www-data {} +
echo '* * * * * php /var/www/pterodactyl/artisan schedule:run >> /dev/null 2>&1' | crontab -
if [ "$web" = apache ]; then
  a2enmod -q rewrite; a2dissite -q 000-default; a2ensite -q pterodactyl
  services="php8.3-fpm apache2 cron pteroq"
else
  ln -sf /etc/nginx/sites-available/pterodactyl.conf /etc/nginx/sites-enabled/pterodactyl.conf
  services="php8.3-fpm nginx cron pteroq"
fi
for u in $services; do systemctl enable --now "$u"; done
