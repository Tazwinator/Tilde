# Tilde on a server, in a browser

Besides the desktop app, Tilde runs as a small web server, `tilde-server`
(`crates/tilde-server`). It serves the same screens and answers the same
commands as the desktop app, by calling the same code in
`crates/tilde-app`. You play it in any browser, with speech. The
`Dockerfile` packages it with the word database, Piper with its Castilian
voice, and espeak-ng as a fallback.

There is one profile and one password, as on the desktop: everyone who gets
in plays as you.

## On a machine with Podman, updating itself

`deploy/` keeps a server on the newest `master`. It needs Podman 5 and
systemd (Debian 13 has both), and no sudo. The server builds the image
itself, so nothing depends on a registry or on somebody else's build
minutes.

```sh
git clone --depth 1 https://github.com/Tazwinator/Tilde ~/tilde
cd ~/tilde/deploy
cp .env.example .env && chmod 600 .env
nano .env                    # the password the browser will ask for
./tilde-update               # the first run builds and installs it
loginctl enable-linger       # keep it running when you are logged out
```

Then open `http://<the machine>:8080`. Any user name works.

The first build takes a few minutes, about 1.5 GB of memory and 5 GB of
disk. Later ones only build what changed.

### What is where

| | |
| --- | --- |
| `~/tilde/` | A clone for the server alone, on the version that is running. Not one to work in |
| `~/tilde/deploy/.env` | The password |
| `~/.config/containers/systemd/tilde.container` | The service, which Podman turns into `tilde.service` |
| `~/.config/systemd/user/tilde-update.{service,timer}` | The nightly update |
| Podman volume `tilde-data` | Your progress, backups and the speech cache |

`tilde-update` writes the three systemd files again from `deploy/` on every
update. Settings of your own go beside them, for example another port, in
`~/.config/containers/systemd/tilde.container.d/port.conf`:

```ini
[Container]
PublishPort=
PublishPort=8090:8080
```

### Looking after it

```sh
systemctl --user status tilde              # is it well?
journalctl --user -u tilde                 # what it says
systemctl --user start tilde-update        # update now, not tonight
journalctl --user -u tilde-update          # what the updates did
systemctl --user list-timers tilde-update  # when the next one is
systemctl --user --failed                  # an update that failed is here
curl localhost:8080/healthz                # which commit is running
```

### What an update does

Every night at about 04:30 it fetches `master`. If there is something new:

1. It builds the image. If that fails, nothing else happens.
2. It stops Tilde and copies your progress to `before-update/` in the
   volume.
3. It starts the new version and waits until it answers.
4. If it doesn't, the old version and that copy are put back. The version
   that failed isn't tried again, and `tilde-update` shows as failed until
   there is a newer one.

An update cuts off a session that is being played. What was already
answered is saved, and the page says what happened.

To go back a version by hand: `git revert` on `master` and update. The
image before the current one is kept as `localhost/tilde:previous`.

To follow another repository (a Forgejo of your own, say), change the
clone's remote: `git -C ~/tilde remote set-url origin <url>`.

### Taking it off again

```sh
systemctl --user disable --now tilde-update.timer
systemctl --user stop tilde
rm ~/.config/containers/systemd/tilde.container ~/.config/systemd/user/tilde-update.*
systemctl --user daemon-reload
podman rmi localhost/tilde:current localhost/tilde:previous localhost/tilde:next
rm -rf ~/tilde
podman volume rm tilde-data   # your progress: export a backup in Ajustes first
```

## With Docker, by hand

```sh
docker build -t tilde .
docker run -d --name tilde -p 8080:8080 --restart unless-stopped \
  -e TILDE_PASSWORD='something long' -e TZ=Europe/London \
  -v tilde-data:/data tilde
```

`--build-arg PIPER=0` leaves Piper out and speaks with espeak-ng only.

## Your progress

It is all in the volume: `tilde_user.db`, and `backups/` with an automatic
backup after every session (the newest 10). In Ajustes, "Exportar ahora"
downloads a backup, every listed one has a "Descargar" link, and "Restaurar
desde archivo…" uploads one. A backup from the desktop app restores here and
the other way round.

The volume is on one disk. Export a backup now and then, or include the
volume in whatever backs that machine up.

One data directory is used by one Tilde at a time: a second server on the
same volume refuses to start.

## Reaching it from outside your network

The password goes over plain HTTP, so it is as private as your network. To
play away from home, use a VPN such as Tailscale or WireGuard. If it has to
be on the internet, put a reverse proxy with HTTPS in front (Caddy, Traefik)
and publish the port on `127.0.0.1` only.

## Settings of `tilde-server`

| Variable | In the image | What it does |
| --- | --- | --- |
| `TILDE_PASSWORD` | not set | What the browser asks for. Without it, anyone who can reach the port plays as you |
| `TZ` | UTC | Where the day ends for statistics, and the times on backups. The Podman service follows the machine |
| `TILDE_ADDR` | `0.0.0.0:8080` | Where it listens |
| `TILDE_DATA_DIR` | `/data` | Progress, backups and the speech cache |
| `TILDE_CONTENT_DB` | `/opt/tilde/content.db` | The word database |
| `TILDE_WEB_DIR` | `/opt/tilde/web` | The built screens |
| `TILDE_TTS_DIR` | `/opt/tilde/tts` | Piper and its voice |
| `TILDE_VERSION` | not set | What `/healthz` and the log call this version |

## Working on it

```sh
npm ci && npm run build
TILDE_CONTENT_DB=src-tauri/resources/content.db cargo run -p tilde-server
```

It looks for Piper in `$TILDE_TTS_DIR`, `<data>/tts` and
`~/.local/share/tilde/tts`, where `scripts/setup-tts.sh` puts it.

`src/lib/api.ts` is the only place the screens reach the Rust side. In the
desktop app it uses Tauri's `invoke`. In a browser it sends
`POST /api/<command>` with the same arguments as JSON, and the server
answers with the same JSON, or an error message with a 4xx/5xx status.
`inBrowser` from the same file hides what only the desktop can do. A new
command needs a line in the `commands!` table in `crates/tilde-server`,
beside its wrapper in `src-tauri`; a test fails if it is missing.

`scripts/check.sh --image` builds the image and tries it the way a server
runs it (`deploy/test.sh`): a first install, speech, an update, a version
that breaks the progress and dies, and the one that fixes it.
