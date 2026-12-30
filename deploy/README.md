# Tools Support server

**English** · [Русский](README.ru.md)

Keeps the team and its tokens, gives out base triggers and new versions of the app.
You need a Linux server (x86-64, 1 GB of memory is enough) and a domain such as `tools.example.com`.

## Build

The program is one static file. From the root of the repository:

```sh
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target x86_64-unknown-linux-gnu -p ts-server
cp target/x86_64-unknown-linux-gnu/release/tools-support-server deploy/
```

## Install with Docker

1. Point the domain at the server (an A record) and open ports 80 and 443.
2. Install [Docker](https://docs.docker.com/engine/install/).
3. Copy this folder to the server and run in it:

   ```sh
   sudo sh install.sh tools.example.com
   ```

The HTTPS certificate comes by itself. At the end the script shows the **setup code** for the first lead.
It is also in `data/setup-code.txt` until it is used.

## The app for the team

1. Put `server.txt`, `lead.cmd` (from `tools/`) and `WebView2Loader.dll`, if the build made one, next to `ToolsSupport.exe`.
2. Write the address into `server.txt`: `https://tools.example.com`, without the `#`.
3. Zip the folder as `ToolsSupport.zip` and put it into `data` on the server. The team downloads it from `https://tools.example.com/download`.

## The first lead

1. Open `lead.cmd` in the folder of the app and type `lead`.
2. Answer the questions: name, surname, setup code.
3. Paste the token on the sign-in screen within 7 days.

After that tokens are made in the app: **Team → Create token**.

## The data folder

| File | Put there by | What for |
|---|---|---|
| `team.json` | the server | The team. Holds digests, not tokens. **Back this file up.** |
| `setup-code.txt` | the server | The code for the first lead. Gone once they are in. |
| `base.txt` | you | Base triggers. New people get them at once, the others see "Update from the server". |
| `ToolsSupport.zip`, `version.txt` | you | A new version of the app. `version.txt` holds only the number, such as `1.1.0`. |

No restart is needed after changing files. If the server cannot see a new file, run `install.sh` again: it puts the permissions right.

## Every lead has lost their token

```sh
sudo touch data/new-lead
sudo docker compose restart server
sudo cat data/setup-code.txt
```

This is a new setup code. The rest of the team stays as it is.

## Day to day

```sh
sudo docker compose ps              # is it running
sudo docker compose logs server     # who changed what in the team
sudo sh install.sh                  # update: replace the files of this folder first, leave data alone
```

## Without Docker

```sh
sudo mkdir -p /opt/tools-support
sudo cp tools-support-server /opt/tools-support/ && sudo chmod 755 /opt/tools-support/tools-support-server
sudo cp tools-support.service /etc/systemd/system/
sudo systemctl enable --now tools-support
sudo cat /var/lib/tools-support/setup-code.txt
```

The server listens on `127.0.0.1:8080` over plain HTTP. Put nginx or Caddy with a certificate in front of it:
the app does not send a token to an outside address without HTTPS.

## Try it on your own computer

1. Run `cargo run --release -p ts-server`. A `data` folder with the code appears next to it.
2. Write `http://127.0.0.1:8080` into `server.txt` of the app.

---

Design and development, from first sketch to release: [Bielov Solutions](https://www.bielovsolutions.com)
