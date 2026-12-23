#!/bin/bash
# Pone o renueva el token de Prime sin enseñarlo: sudo bash /opt/rl-ranks/server/token.sh
set -eu
file=/etc/rl-ranks.env
read -rsp 'Pega el token de Prime (no se ve) y pulsa Intro: ' token
echo
# Primero se comprueba: si está mal copiado, el que había sigue funcionando.
if ! PRIME_TOKEN="$token" node "$(dirname "$0")/index.js" --check; then
  echo 'Prime no lo acepta: no se ha cambiado nada.'
  exit 1
fi
[ -e "$file" ] || install -m 600 /dev/null "$file"
sed -i '/^PRIME_TOKEN=/d' "$file"
printf 'PRIME_TOKEN=%s\n' "$(printf %s "$token" | tr -d '[:space:]')" >> "$file"
systemctl restart rl-ranks
echo 'Token guardado y servidor reiniciado.'
