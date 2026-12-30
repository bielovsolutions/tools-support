# Server for Tools Support

[English](README.md) · **Norsk**

Serveren tar vare på teamet og tokenene, og deler ut grunnsettet av triggere og nye versjoner av appen.
Du trenger en Linux-server (x86-64, 1 GB minne holder) og et domene, for eksempel `tools.example.com`.

## Bygg

Programmet er én frittstående fil. Kjør dette fra roten av repoet:

```sh
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target x86_64-unknown-linux-gnu -p ts-server
cp target/x86_64-unknown-linux-gnu/release/tools-support-server deploy/
```

## Installer med Docker

1. Pek domenet mot serveren (en A-post) og åpne portene 80 og 443.
2. Installer [Docker](https://docs.docker.com/engine/install/).
3. Kopier denne mappen til serveren og kjør dette i den:

   ```sh
   sudo sh install.sh tools.example.com
   ```

HTTPS-sertifikatet ordnes automatisk. Til slutt viser skriptet **oppsettskoden** til den første lederen.
Den ligger også i `data/setup-code.txt` til den er brukt.

## Appen til teamet

1. Legg `server.txt`, `lead.cmd` (fra `tools/`) og `WebView2Loader.dll`, hvis byggingen laget en, ved siden av `ToolsSupport.exe`.
2. Skriv adressen i `server.txt`: `https://tools.example.com`, uten `#`.
3. Pakk mappen som `ToolsSupport.zip` og legg den i `data` på serveren. Teamet laster den ned fra `https://tools.example.com/download`.

## Den første lederen

1. Åpne `lead.cmd` i mappen til appen og skriv `lead`.
2. Svar på spørsmålene: fornavn, etternavn og oppsettskode.
3. Lim inn tokenet på innloggingssiden innen 7 dager.

Deretter lages tokener i appen: **Team → Create token**.

## Mappen data

| Fil | Legges der av | Brukes til |
|---|---|---|
| `team.json` | serveren | Teamet. Inneholder fingeravtrykk, ikke tokener. **Ta sikkerhetskopi av denne filen.** |
| `setup-code.txt` | serveren | Koden til den første lederen. Forsvinner når lederen er inne. |
| `base.txt` | deg | Grunnsettet av triggere. Nye brukere får det med en gang, de andre ser «Update from the server». |
| `ToolsSupport.zip`, `version.txt` | deg | En ny versjon av appen. `version.txt` inneholder bare nummeret, for eksempel `1.1.0`. |

Du trenger ikke å starte serveren på nytt når du endrer filer. Hvis serveren ikke ser en ny fil, kjør `install.sh` igjen, så rettes tilgangen.

## Alle lederne har mistet tokenet sitt

```sh
sudo touch data/new-lead
sudo docker compose restart server
sudo cat data/setup-code.txt
```

Dette gir en ny oppsettskode. Resten av teamet blir som før.

## Daglig drift

```sh
sudo docker compose ps              # kjører den?
sudo docker compose logs server     # hvem som endret hva i teamet
sudo sh install.sh                  # oppdatering: bytt ut filene i mappen først, men la data være
```

## Uten Docker

```sh
sudo mkdir -p /opt/tools-support
sudo cp tools-support-server /opt/tools-support/ && sudo chmod 755 /opt/tools-support/tools-support-server
sudo cp tools-support.service /etc/systemd/system/
sudo systemctl enable --now tools-support
sudo cat /var/lib/tools-support/setup-code.txt
```

Serveren lytter på `127.0.0.1:8080` over vanlig HTTP. Sett nginx eller Caddy med sertifikat foran:
appen sender ikke et token til en ekstern adresse uten HTTPS.

## Prøv på din egen maskin

1. Kjør `cargo run --release -p ts-server`. En `data`-mappe med koden dukker opp ved siden av.
2. Skriv `http://127.0.0.1:8080` i `server.txt` til appen.

---

Design og utvikling, fra første skisse til lansering: [Bielov Solutions](https://www.bielovsolutions.com)
