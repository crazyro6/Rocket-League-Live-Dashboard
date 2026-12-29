#!/bin/bash
# Instala o actualiza el servidor de rangos (README.md): sudo bash rl-ranks/instalar.sh
# Si el nuevo no arranca, vuelve a dejar el que había.
set -eu
from=$(cd "$(dirname "$0")" && pwd)
dir=/usr/local/lib/rl-ranks
unit=/etc/systemd/system/rl-ranks.service

"$from/rl-ranks" --version # si no es para esta máquina, se para aquí sin tocar nada

old=$(mktemp -d)
trap 'rm -rf "$old"' EXIT
if [ -e "$unit" ]; then cp "$unit" "$old/unit"; fi
if [ -d "$dir" ]; then cp -a "$dir" "$old/dir"; fi

mkdir -p "$dir"
install -m 755 "$from/rl-ranks" "$from/token.sh" "$dir/"
install -m 644 "$from/rl-ranks.service" "$unit"
systemctl daemon-reload
systemctl enable -q rl-ranks

if [ ! -e /etc/rl-ranks.env ]; then
  echo "Instalado. Falta el token: sudo bash $dir/token.sh"
  exit
fi
systemctl restart rl-ranks
port=$(sed -n 's/^PORT=//p' /etc/rl-ranks.env)
# Cualquier respuesta vale: /health también da error si lo que falla es Prime.
for _ in 1 2 3 4 5 6 7 8 9 10; do
  sleep 1
  if curl -s -o /dev/null "http://127.0.0.1:${port:-8787}/health" && systemctl is-active -q rl-ranks; then
    echo 'Servidor nuevo en marcha.'
    exit
  fi
done

echo 'El servidor nuevo no arranca (journalctl -u rl-ranks).' >&2
if [ -e "$old/unit" ]; then
  cp "$old/unit" "$unit"
  if [ -d "$old/dir" ]; then install -m 755 "$old/dir/rl-ranks" "$old/dir/token.sh" "$dir/"; fi
  systemctl daemon-reload
  systemctl restart rl-ranks
  echo 'Se ha vuelto a poner el de antes.' >&2
fi
exit 1
