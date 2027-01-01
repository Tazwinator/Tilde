# Tilde on a server, in a browser

Besides the desktop app, Tilde runs as a small web server, `tilde-server`
(`crates/tilde-server`). It serves the same screens and answers the same
commands as the desktop app, by calling the same code in
`crates/tilde-app`. You play it in any browser, on a computer or a phone, with
speech: Piper with its Castilian voice, or espeak-ng if Piper is missing. It
also understands what you say aloud, with Kroko, on the server itself.

There is one profile and one password, as on the desktop: everyone who gets
in plays as you.

## In a container of its own, updating itself

This is for a Debian 13 container (LXC) on Proxmox with nothing else in it.
Any other Debian 13 machine works the same. Tilde runs there directly, as a
systemd service, and `deploy/` keeps it on the newest version that passed
every check on GitHub. The container builds each version itself, so nothing
depends on a registry or on somebody else's build minutes. Only the word
database is a download, from Tilde's releases on GitHub
([WORD_DATABASE.md](WORD_DATABASE.md)).

### The container

| | |
| --- | --- |
| Template | `debian-13-standard` |
| Unprivileged | yes |
| Nesting | yes, because systemd in Debian 13 needs it, and [the box Tilde runs in](#if-somebody-finds-a-way-in) too |
| Cores | 2 |
| Memory, swap | 2048 MB, 512 MB. Only building needs that much |
| Disk | 8 GB |
| Network | an address that stays the same: a static one, or DHCP with a reservation |
| Start at boot | yes (Options, once it exists) |

If Proxmox answers "unsupported debian version", update Proxmox: the
template is newer than it is.

### Installing

In the container, as root:

```sh
apt update && apt full-upgrade -y
apt install -y --no-install-recommends git curl ca-certificates build-essential rustup nodejs npm espeak-ng
timedatectl set-timezone Europe/London
git clone --depth 1 https://github.com/Tazwinator/Tilde /opt/tilde/src
/opt/tilde/src/deploy/install
```

It asks you for a password, builds Tilde in a few minutes, and says where
to open it. Any user name works.

**From then on the container trusts this repository with everything in it.**
Every night it builds the newest version on `master` that passed the checks
there, and installs it as root, the updater included. The checks find
mistakes, not bad intentions: whoever can push to `master` can do anything in
the container. If that is you, log in to GitHub with a second factor, and let
GitHub protect `master`: changes only through pull requests whose checks have
passed. If it isn't, follow a copy of your own
([another repository](#what-an-update-does)), and take over changes once you
have read them.

The time zone (yours; a new container is on UTC) decides when a new day
starts, at 04:00, for your reviews and your statistics, and when the night is
for updates.

### What is where

| | |
| --- | --- |
| `/etc/tilde.env` | The password, and any other [setting](#settings-of-tilde-server) |
| `/var/lib/tilde/` | Your progress, backups and the speech cache |
| `/opt/tilde/current` | The version that is running, in `releases/`. The one before it is kept there too |
| `/opt/tilde/src/` | A clone to build from. Not one to work in |
| `/opt/tilde/tts/` | Piper and its voice, and in `hearing/` what understands yours |
| `/usr/local/sbin/tilde-update` | The updater |
| `/etc/systemd/system/tilde*` | `tilde.service`, and the updater's service and timer |

Every update writes the last two again.

### If somebody finds a way in

Tilde runs as a user of its own, `tilde`, in a box that systemd makes
(`deploy/tilde.service`). It sees an almost empty machine: Debian's programs
and `/etc`, the version that is running, Piper and Kroko, and `/var/lib/tilde/`, the
only one of those it can write to. Whoever finds a hole in Tilde gets your
progress, what Tilde was started with (its password and ntfy's token), and
the network as the container has it. They can't change Tilde or become
another user. What a firewall doesn't let the container reach, they can't
either.

It is built by a third user, `tilde-build`, because a build runs code from
hundreds of npm and Rust packages. That code can't read your progress or
your password, or change the updater. What it builds is what you play,
though, so a bad package that gets into `master` is in the box with your
progress.

This is what Tilde sees, run as root (`ls /var/lib` there shows only `tilde`):

```sh
nsenter -t "$(systemctl show -P MainPID tilde)" -m ls / /opt/tilde
```

To keep your progress on another disk, mount that disk at `/var/lib/tilde`:
it is the only place that the box and the updates know.

### Looking after it

```sh
systemctl status tilde                # is it well?
journalctl -u tilde                   # what it says
systemctl start tilde-update          # update now, not tonight
journalctl -u tilde-update            # what the updates did
systemctl list-timers tilde-update    # when the next one is
systemctl --failed                    # an update that failed is here
/usr/local/sbin/tilde-update test-message   # try the messages to your phone
curl localhost:8080/healthz           # which commit is running
nano /etc/tilde.env                   # another password; then:
systemctl restart tilde
```

Debian's own updates (`apt update && apt upgrade`) are yours to do. To have
it install the security ones by itself, every day:
`apt install -y unattended-upgrades`.

### What an update does

Every night at about 05:00 it asks GitHub for the newest version on `master`
that passed every check there (`.github/workflows/ci.yml`), which takes about
eight minutes from a merge. One that fails them is never installed. If there
is something new:

1. It builds it, and downloads the word database if this version has
   another one. If that fails, nothing else happens.
2. It stops Tilde and copies your progress to
   `/var/lib/tilde/before-update/`.
3. It starts the new version and waits until it answers.
4. If it doesn't, the old version and that copy are put back. The version
   that failed isn't tried again, and `tilde-update` shows as failed until
   there is a newer one.

If the machine goes off in the middle of that, the next update looks at how
Tilde is, and puts the old version and the copy back if it has to.

An update cuts off a session that is being played. What was already
answered is saved. The session ends there, and the page says so, and whether
the last answer got lost. A page that was open
meanwhile, on a computer or a phone, loads the new version by itself the
next time you go to another page in it or start a session.

What an update does comes with the version that is being replaced: a change
to `deploy/tilde-update` works from the update after the one that brings it.

To go back a version by hand: `git revert` on `master` and update.

That can't undo a version that changed how your progress is stored (one
that added to `MIGRATIONS` in `crates/tilde-app/src/db.rs`). Older code
refuses progress that a newer version has saved, so the reverted version
doesn't start, and the update goes back to the one you wanted to undo.
Nothing is lost, but the way out is forward: a new version that keeps the
migration and corrects the rest.

To follow another repository (on a Forgejo of your own, say), change the
clone's remote:

```sh
git -C /opt/tilde/src remote set-url origin <url>
```

Its checks have to run there (`ci.yml`, with Actions switched on), or no
version ever counts as checked, and nothing is installed. On GitHub it has to
be public. A Forgejo has to be version 15 or later, and its address one with
`https://`; if the repository is private, put a token in it that can only
read repositories: `https://<user>:<token>@<host>/<user>/tilde`. What else a
move there takes is in [STATUS.md](STATUS.md#moving-to-a-forgejo).

From an SSH address other than GitHub's, the newest version on `master` is
installed, checked or not: there is no way to ask. Over plain `http://` or
`git://`, anybody on the way there can hand the container code of their own,
and it runs that as root.

The word database still comes from GitHub then: the address is in
`scripts/fetch-content-db.sh`.

### Messages to your phone

Tilde can tell your phone what you would otherwise have to look for in the
log, through an [ntfy](https://ntfy.sh) server of your own. Put these in
`/etc/tilde.env`, the address without the topic, and then
`systemctl restart tilde`:

```sh
TILDE_NTFY_URL=http://ntfy.example
TILDE_NTFY_TOPIC=...
TILDE_NTFY_TOKEN=tk_...
```

`/usr/local/sbin/tilde-update test-message` sends two messages, one from the
updater and one from Tilde itself, or says what is wrong: 401 is a bad token,
403 a token with no right to the topic, and a timeout a firewall, or ntfy
being down. The full path, because a shell from Proxmox's `pct enter` doesn't
look in `/usr/local/sbin` and says "command not found" to the bare name.

| When | Priority |
| --- | --- |
| An update failed, and Tilde still runs | 2, silent |
| An update failed, or there was nothing new, and Tilde doesn't run | 4, loud |
| An update brought a new version, with the titles of what was merged; or updates work again after failing | 2, silent |
| The progress file was damaged or gone at a start, and whether a backup took its place | 3, normal |
| The automatic backup after a session failed | 3, normal |

- An update that fails is told once for each version and each reason, not
  every night, until one goes well. A failing backup is told once until one
  works, or until Tilde restarts.
- Only updates that systemd runs send a message: the nightly one and
  `systemctl start tilde-update`. If you run `tilde-update` by hand, you are
  looking at what it says.
- If one of the three settings is missing, nothing is sent. If a message
  can't be sent, the log says so (`journalctl -u tilde -u tilde-update`) and
  everything else goes on. The last two are then tried again, later and
  later, until one arrives; what an update had to say is not.
- There are no reminders to practise, and there won't be: no streaks, goals
  or guilt.
- Tilde's own messages, the last two, need an `http://` address: it is built
  without TLS.

## With Docker or Podman, by hand

The `Dockerfile` packages the same thing as an image. Nothing here updates
it.

```sh
./scripts/fetch-content-db.sh
docker build -t tilde .
docker run -d --name tilde -p 8080:8080 --restart unless-stopped \
  -e TILDE_PASSWORD='something long' -e TZ=Europe/London \
  -v tilde-data:/data tilde
```

`--build-arg PIPER=0` leaves out Piper, and speaks with espeak-ng only, and
Kroko, and doesn't say what it understood of you.

## Your progress

It is all in `/var/lib/tilde` (the volume, with Docker): `tilde_user.db`, and `backups/` with an automatic
backup after every session and story. The newest 10 stay, one of each of the
last 7 days, and one of each of the last 8 weeks. In Ajustes, "Exportar ahora"
downloads a backup, every listed one has a "Descargar" link, and "Restaurar
desde archivo…" uploads one. A backup from the desktop app restores here and
the other way round.

Before a new version changes the progress file, it keeps a copy there for
good, `tilde-before-update-…zip`. An older version can't open the file after
that. To go back to one, stop Tilde, put the `user.db` in that zip in place of
`tilde_user.db`, and delete `tilde_user.db-wal` and `tilde_user.db-shm`. Then
`chown tilde: /var/lib/tilde/tilde_user.db`, or Tilde can't save anything in
it. What was played since the update is lost.

If the progress file is damaged or gone when Tilde starts, the newest backup
takes its place, and the first screen says so. The damaged file stays beside
it, as `tilde_user.db.damaged-…`. Two small files go with the progress:
`device.json` (which server this is, for the names of the backups) and, until
you have read what it says, `notice.json`.

That is one disk. Let Proxmox back the whole container up (Datacenter,
Backup), or export a backup now and then. To have the backups themselves on
another disk, mount that disk at `/var/lib/tilde/backups` and give it to
Tilde (`chown tilde: /var/lib/tilde/backups`). With Docker, add
`-v /somewhere/else:/data/backups`; the folder has to belong to user 1000.
If that disk isn't there one day, the mount point is: then Tilde can't
tell, and writes into it.

One data directory is used by one Tilde at a time: a second server on the
same one refuses to start.

## Reaching it from outside your network

The password goes over plain HTTP, so it is as private as your network. To
play away from home, use a VPN such as Tailscale or WireGuard. If it has to
be on the internet, put a reverse proxy with HTTPS in front (Caddy, Traefik)
and let only the proxy reach Tilde's port.

No other page can show Tilde inside itself, a dashboard with frames neither:
the browser refuses. Otherwise any page could put an invisible Tilde, with you
logged in, under your clicks.

HTTPS is also what speaking takes, at home too: browsers give a page the
microphone only over HTTPS, or on the computer that Tilde runs on. Over plain
HTTP everything else works, and Tilde doesn't ask you to say anything.

## On your phone, as an app

Tilde can have an icon on your phone and open without the browser's bars.
Use its `https://` address, with a certificate that the phone trusts, which
takes a reverse proxy in front: on plain `http://` Android only makes a
bookmark.

- **Android**: open Tilde in Chrome, then ⋮, "Add to Home screen", "Install".
- **iPhone**: open Tilde in Safari, then Share, "Add to Home Screen", and
  leave "Open as Web App" on.

It is the same Tilde, on your server: the phone has to reach it, at home or
over your VPN, and an update needs nothing from you. An icon that was on the
phone before is only a bookmark: remove it and add it again.

- The manifest and the icons are the only files, with `/healthz`, that Tilde
  gives without the password. Phones ask for them without it. They hold
  nothing of yours.
- Chrome has the Android app made by a server of Google's, which is told
  Tilde's address, name and icon for that. It learns neither the password nor
  anything you do in Tilde.
- The app asks for the password again when the browser behind it has been
  closed, as the browser does.

## Settings of `tilde-server`

In `/etc/tilde.env`, one `NAME=value` on each line, and then
`systemctl restart tilde`. With Docker, `-e NAME=value`.

| Variable | In the container | In the image | What it does |
| --- | --- | --- | --- |
| `TILDE_PASSWORD` | asked for | not set | What the browser asks for. Without it, anyone who can reach the port plays as you |
| `TILDE_ADDR` | `0.0.0.0:8080` | `0.0.0.0:8080` | Where it listens: an address or a host name, and a port. `localhost:8080` is for this machine only |
| `TZ` | the container's | UTC | When a new day starts for reviews and statistics (04:00 there), and the times on backups |
| `TILDE_DATA_DIR` | always `/var/lib/tilde`: [mount another disk there](#if-somebody-finds-a-way-in), if you want one. Set to anything else, updates refuse to go on | `/data` | Progress, backups and the speech cache |
| `TILDE_CONTENT_DB` | `/opt/tilde/current/content.db` | `/opt/tilde/content.db` | The word database |
| `TILDE_WEB_DIR` | `/opt/tilde/current/web` | `/opt/tilde/web` | The built screens |
| `TILDE_TTS_DIR` | `/opt/tilde/tts` | `/opt/tilde/tts` | Piper and its voice, and in `hearing/` the speech recogniser |
| `TILDE_VERSION` | the commit | not set | What `/healthz` and the log call this version |
| `TILDE_NTFY_URL` | not set | not set | The address of an ntfy server, without the topic, for [messages to your phone](#messages-to-your-phone) |
| `TILDE_NTFY_TOPIC` | not set | not set | The topic they go to |
| `TILDE_NTFY_TOKEN` | not set | not set | A token that may write to it. Without all three, nothing is sent |

## Working on it

```sh
./scripts/fetch-content-db.sh
npm ci && npm run build
TILDE_CONTENT_DB=src-tauri/resources/content.db cargo run -p tilde-server
```

It looks for Piper in `$TILDE_TTS_DIR`, `<data>/tts` and
`~/.local/share/tilde/tts`, where `scripts/setup-tts.sh` puts it, and there
too for the speech recogniser, which `scripts/setup-hearing.sh` puts there.

`src/lib/api.ts` is the only place the screens reach the Rust side. In the
desktop app it uses Tauri's `invoke`. In a browser it sends
`POST /api/<command>` with the same arguments as JSON, and the server
answers with the same JSON, or an error message with a 4xx/5xx status
(`src/lib/http.ts`). An answer that isn't JSON is a failure, never "nothing".
`inBrowser` from the same file hides what only the desktop can do. A new
command needs a line in the `commands!` table in `crates/tilde-server`,
beside its wrapper in `src-tauri`; a test fails if it is missing.

`scripts/check.sh --server` installs Tilde in a throwaway Debian 13
machine, with the commands above (`deploy/test.sh`), and gives it an
update, a version that breaks the progress and dies, one that is cut off, a
build that is up to no good, and the one that fixes it, with a stand-in for
ntfy. It needs Podman or Docker.
