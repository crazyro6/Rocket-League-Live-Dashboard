# Servidor de rangos

Guarda el token de Prime y solo responde "rango y estadísticas de este jugador", para que
quien use la app no necesite cuenta en Prime.

```
App → https://roypara.com/api/rank (Worker) → túnel con Cloudflare Access → este servidor → Prime
```

- `GET /rank?id=Epic|abc|0&name=Fulano`: el perfil. Con `&fresh=1`, como mucho 30 s de
  antigüedad (tu MMR al acabar); sin él, 15 min.
- `GET /health`: estado y caducidad del token. No gasta Prime y el túnel no la publica.

Solo escucha en `127.0.0.1:8787`. Límites, al principio de `index.js`: 60 consultas por minuto
y por IP, y 120 peticiones por minuto a Prime en total. Si Prime rechaza el token, espera 5 min
antes de volver a probar. El registro no guarda ni el token ni a quién se busca.

## Renovar el token (una vez al mes)

El acceso de Prime caduca al mes; lo renueva @steveloper en Discord.

1. En <https://prime.rocketplanet.gg/access>, con la **cuenta secundaria**, pulsa **Copy token**.
   Con la cuenta con la que juegas, Prime te echaría de la partida.
2. En la Pi, cambia la línea `PRIME_TOKEN=` y guarda (Ctrl+O, Intro, Ctrl+X):
   `sudo nano /etc/rl-ranks.env`
3. `sudo systemctl restart rl-ranks`
4. `curl -s localhost:8787/health` debe dar `"ok":true` y la fecha nueva en `expiresAt`.

Desde 7 días antes lo avisa a diario en el registro (`journalctl -u rl-ranks`). Para que llegue
también al móvil, añade a `/etc/rl-ranks.env` una dirección que acepte un POST con texto, por
ejemplo un tema de [ntfy](https://ntfy.sh) con un nombre difícil de adivinar:
`ALERT_URL=https://ntfy.sh/<tema>`.

## Instalar en la Raspberry

Necesita Node 20 o posterior y git. No hay que instalar paquetes de npm.

```bash
sudo git clone --depth 1 -b tauri https://github.com/crazyro6/Rocket-League-Live-Dashboard /opt/rl-ranks
sudo install -m 600 /dev/null /etc/rl-ranks.env
sudo nano /etc/rl-ranks.env          # PRIME_TOKEN=...
sudo cp /opt/rl-ranks/server/rl-ranks.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now rl-ranks
```

**Comprobar la cuenta antes de abrirlo.** Esto dice de qué cuenta es el token (no la uses para jugar):

```bash
sudo sh -c 'set -a; . /etc/rl-ranks.env; node /opt/rl-ranks/server/index.js --check'
```

**Túnel:** en la configuración de `cloudflared`, antes de la regla final, y reiniciarlo:

```yaml
  - hostname: radar.roypara.com
    path: ^/rank$
    service: http://localhost:8787
```

Access ya cierra todo `radar.roypara.com`: solo entra el Worker de roypara.com, que atiende
`/api/rank` y pasa la IP de quien pregunta en `x-client-ip`.

**Actualizar:** `sudo git -C /opt/rl-ranks pull && sudo systemctl restart rl-ranks`
