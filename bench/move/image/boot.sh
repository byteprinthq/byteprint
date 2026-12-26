#!/bin/bash
# What a machine does when it starts: the enabled services, and here also the two pretended Wings.
rm -rf /run/mv-units
for u in mariadb redis-server php8.3-fpm cron nginx apache2 pteroq; do
  [ -e "/etc/systemd/system/multi-user.target.wants/$u.service" ] && systemctl start "$u"
done
PHP_CLI_SERVER_WORKERS=2 php -S 0.0.0.0:8080 /opt/mv/wings.php >/dev/null 2>&1 &
PHP_CLI_SERVER_WORKERS=2 php -S 0.0.0.0:8081 /opt/mv/wings.php >/dev/null 2>&1 &
exec sleep infinity
