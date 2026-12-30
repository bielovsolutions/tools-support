#!/bin/sh
# ────────────────────────────────────────────────────────────
#   Tools Support
#   Design and development, from first sketch to release:
#   Bielov Solutions · https://www.bielovsolutions.com
# ────────────────────────────────────────────────────────────
# Installs or updates the server:  sudo ./install.sh tools.example.com
set -eu
cd "$(dirname "$0")"

fail() { echo "$1" >&2; exit 1; }

# An update takes the domain from the last time.
domain=${1:-$(sed -n 's/^DOMAIN=//p' .env 2>/dev/null || true)}
case $domain in
    '') fail "Укажите домен: sudo ./install.sh tools.example.com" ;;
    *[!A-Za-z0-9.-]* | .* | -* | *.) fail "Нужен только домен, без https:// и слэшей: tools.example.com" ;;
    *.*) ;;
    *) fail "Нужен полный домен: tools.example.com" ;;
esac
docker compose version >/dev/null 2>&1 || fail "Нужен Docker с Compose: https://docs.docker.com/engine/install/"

mkdir -p data
user=$(id -u)
group=$(id -g)
if [ "$user" = 0 ]; then
    # The server itself never runs as root.
    user=10001
    group=10001
    chown -R "$user:$group" data
fi
chmod 700 data
chmod +x tools-support-server
printf 'DOMAIN=%s\nUSER_ID=%s\nGROUP_ID=%s\n' "$domain" "$user" "$group" > .env

docker compose up -d --build --force-recreate

echo
i=0
while [ "$i" -lt 10 ]; do
    [ -n "$(docker compose ps -q --status running server)" ] && break
    i=$((i + 1))
    sleep 1
done
[ "$i" -lt 10 ] || { docker compose logs --tail 20 server; fail "Сервер не запустился, причина выше."; }
sleep 1

echo "Сервер запущен. Проверка: https://$domain/health должен ответить ok (первый раз сертификат может ждать минуту)."
if [ -f data/setup-code.txt ]; then
    echo
    echo "Код установки, он нужен только первому руководителю (файл lead.cmd в папке приложения):"
    cat data/setup-code.txt
fi
