# Servidor de rangos

Guarda el token de Prime y solo responde "rango y estadísticas de este jugador", para que
quien use la app no necesite cuenta en Prime.

```
App → https://roypara.com/api/rank (Worker) → túnel con Cloudflare Access → este servidor → Prime
```

- `GET /rank?id=Epic|abc|0&name=Fulano`: el perfil. Con `&fresh=1`, como mucho 30 s de
  antigüedad (tu MMR al acabar); sin él, 15 min.
- Con `&full=1`, el perfil completo de la pestaña **Perfil**. También se puede pedir sin `id`,
  por nombre: `platform=Epic&name=Fulano` (o `Steam`, `PS4`, `XboxOne`).
- `GET /health`: estado y caducidad del token. No gasta Prime y el túnel no la publica.

Solo escucha en `127.0.0.1:8787`. Límites, al principio de `src/ranks.rs`: 60 consultas por minuto
y por IP, y 120 peticiones por minuto a Prime en total. Si Prime rechaza el token, espera 5 min
antes de volver a probar. El registro no guarda ni el token ni a quién se busca.

## Renovar el token (una vez al mes)

El acceso de Prime caduca al mes; lo renueva @steveloper en Discord.

1. En <https://prime.rocketplanet.gg/access>, con la **cuenta secundaria**, pulsa **Copy token**.
   Con la cuenta con la que juegas, Prime te echaría de la partida.
2. En la Pi: `sudo bash /usr/local/lib/rl-ranks/token.sh`, y pégalo cuando lo pida. Dice hasta
   cuándo vale y de qué cuenta es; si Prime no lo acepta, deja el que había.

Desde 7 días antes lo avisa a diario en el registro (`journalctl -u rl-ranks`). Para que llegue
también al móvil, añade a `/etc/rl-ranks.env` una dirección que acepte un POST con texto, por
ejemplo un tema de [ntfy](https://ntfy.sh) con un nombre difícil de adivinar:
`ALERT_URL=https://ntfy.sh/<tema>`.

## Instalar en la Raspberry

Necesita un sistema de 64 bits. Es un solo programa, sin nada más que instalar:

```bash
curl -fL https://github.com/crazyro6/Rocket-League-Live-Dashboard/releases/download/servidor/rl-ranks-arm64.tar.gz | tar xz
sudo bash rl-ranks/instalar.sh
sudo bash /usr/local/lib/rl-ranks/token.sh
```

El último pide el token y dice de qué cuenta es: no puede ser la que usas para jugar. Está en
`/etc/rl-ranks.env`, que solo lee root.

**Túnel:** en la configuración de `cloudflared`, antes de la regla final, y reiniciarlo:

```yaml
  - hostname: radar.roypara.com
    path: ^/rank$
    service: http://localhost:8787
```

Access ya cierra todo `radar.roypara.com`: solo entra el Worker de roypara.com, que atiende
`/api/rank` y pasa la IP de quien pregunta en `x-client-ip`.

**Actualizar:** las dos primeras líneas de arriba. El token se conserva, y si el nuevo no arranca
vuelve a dejar el que había. Sirve también para pasar desde la versión de Node, que estaba en
`/opt/rl-ranks`; cuando el nuevo lleve unos días bien, esa carpeta se puede borrar.

## Desarrollo

Rust: `cargo test` y `cargo run` (con `PRIME_TOKEN` en el entorno) en esta carpeta. Lo que habla con
Prime está en [`prime/`](../prime), que también usa la app. Para publicar un cambio, con él en `main`:
**Actions → Servidor → Run workflow**.
