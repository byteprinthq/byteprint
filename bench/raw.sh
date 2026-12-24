cd /app
for e in good needs-good notes bad-migration root-one root-two wrong-panel broken-manifest syntax clean-style repaints escapes throws; do
 echo "##### $e"; php artisan p:extension:install /tmp/ext/$e.byp --enable --no-interaction >/tmp/o 2>&1; c=$?; grep -v '^ *$' /tmp/o | cut -c1-330 | head -6; echo "exit=$c"
done
echo; curl -s -o /dev/null -w 'home %{http_code} %{size_download}\n' http://127.0.0.1/
php artisan p:extension:list
echo "##### kills"; php artisan p:extension:install /tmp/ext/kills.byp --enable --no-interaction; echo "exit=$?"
curl -s -o /dev/null -w 'home %{http_code} %{size_download}\n' http://127.0.0.1/
php artisan p:extension:list | head -3; echo "list exit=$?"
echo "-- with extensions off"; PTERODACTYL_EXTENSIONS_ENABLED=false php artisan p:extension:disable kills; echo "exit=$?"
curl -s -o /dev/null -w 'home %{http_code} %{size_download}\n' http://127.0.0.1/
