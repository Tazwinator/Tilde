# Tilde in a browser (Docker)

Besides the desktop app, Tilde runs as a small web server,
`tilde-server` (`crates/tilde-server`). It serves the same screens and
answers the same commands as the desktop app, by calling the same code in
`crates/tilde-app`. You play it in any browser, on a phone too, with speech.

## Run it

```sh
docker compose up -d            # builds the image the first time
# or
docker build -t tilde .
docker run -d --name tilde -p 8080:8080 \
  -e TILDE_PASSWORD='something long' -e TZ=Europe/Madrid \
  -v tilde-data:/data --restart unless-stopped tilde
```

Then open `http://<host>:8080`. The browser asks for the password; any user
name works.

The image holds the server, the built screens, `content.db`, Piper with its
Castilian voice, and espeak-ng as a fallback. Building it downloads Piper
and the voice with `scripts/setup-tts.sh` (pinned and checksummed). Add
`--build-arg PIPER=0` to leave Piper out and use espeak-ng only.

## Settings

| Variable | Default in the image | What it does |
| --- | --- | --- |
| `TILDE_PASSWORD` | not set | The password the browser asks for. Without it, anyone who can reach the port plays as you |
| `TZ` | UTC | Where the day ends for statistics, and the times on backups |
| `TILDE_ADDR` | `0.0.0.0:8080` | Where the server listens |
| `TILDE_DATA_DIR` | `/data` | Progress, backups and the speech cache |
| `TILDE_CONTENT_DB` | `/opt/tilde/content.db` | The word database |
| `TILDE_WEB_DIR` | `/opt/tilde/web` | The built screens |
| `TILDE_TTS_DIR` | `/opt/tilde/tts` | Piper and its voice |

## Your progress

Everything you learn is in the `/data` volume: `tilde_user.db`, and
`backups/` with an automatic backup after every session (the newest 10).
In Ajustes, "Exportar ahora" downloads a backup, every listed backup has a
"Descargar" link, and "Restaurar desde archivo…" uploads one. A backup from
the desktop app restores here and the other way round.

To keep the backups somewhere else (a NAS share, a synced folder), mount
that folder over `/data/backups`. The folder picker from the desktop app is
not in the browser, because the folder is on the server.

One data directory is used by one Tilde at a time. A second server on the
same volume refuses to start.

## Proxmox

Docker runs best in a small VM or in an LXC container with nesting
enabled. In an LXC container:

1. Create a Debian 12 container (1 CPU, 1 GB of memory and 4 GB of disk are
   plenty), and under Options → Features tick **nesting** (and **keyctl**
   for an unprivileged container).
2. Inside it, install Docker (`apt install docker.io docker-compose` or
   Docker's own packages) and git.
3. `git clone https://github.com/Tazwinator/Tilde && cd Tilde`, set
   `TILDE_PASSWORD` and `TZ` in `docker-compose.yml`, and
   `docker compose up -d`.
4. Open `http://<container IP>:8080`.

To update: `git pull && docker compose up -d --build`. Progress stays in
the volume.

## Reaching it from outside your network

There is one profile and only the one password. Prefer a VPN such as
Tailscale or WireGuard over opening the port to the internet. If you do
put it on the internet, put it behind a reverse proxy with HTTPS (Caddy,
Nginx Proxy Manager, Traefik), because Basic auth sends the password with
every request. A reverse proxy that already asks who you are (Authelia,
Authentik) can stand in for `TILDE_PASSWORD`.

## Without Docker

```sh
npm ci && npm run build
cargo build --release -p tilde-server
TILDE_CONTENT_DB=src-tauri/resources/content.db target/release/tilde-server
```

It looks for Piper in `$TILDE_TTS_DIR`, `<data>/tts` and
`~/.local/share/tilde/tts`, where `scripts/setup-tts.sh` puts it.

## How it works

`src/lib/api.ts` is the only place the screens reach the Rust side. In the
desktop app it uses Tauri's `invoke`. In a browser it sends
`POST /api/<command>` with the same arguments as JSON, and the server
answers with the same JSON, or an error message with a 4xx/5xx status.
`inBrowser` from the same file hides what only the desktop can do. Every
command is a plain function over `&AppState` in `crates/tilde-app`. The
desktop shell (`src-tauri`) wraps each one as a Tauri command, and the
server lists them in one `commands!` table in `crates/tilde-server`.
