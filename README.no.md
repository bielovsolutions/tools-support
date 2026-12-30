<p align="center">
  <a href="https://www.bielovsolutions.com"><img src="docs/media/banner.webp" alt="Tools Support. One word. Full answer." width="100%"></a>
</p>

<h1 align="center">Tools Support</h1>

<p align="center">
  En Windows-app for supportteam. Skriv ett kort ord i et hvilket som helst program, så blir det til et ferdig svar.<br>
  Den teller også saker, viser dagens mål og samler teamet på ett sted.
</p>

<p align="center">
  <img alt="Rust 2024" src="https://img.shields.io/badge/Rust-2024-614DE2">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-614DE2">
  <img alt="Leptos 0.8" src="https://img.shields.io/badge/Leptos-0.8-614DE2">
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-171717">
  <img alt="English and Russian" src="https://img.shields.io/badge/Languages-EN%20%7C%20RU-171717">
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Norsk</b> · <a href="CHANGELOG.md">Endringer</a> · <a href="SECURITY.md">Sikkerhet</a> · <a href="deploy/README.no.md">Server</a>
</p>

---

## Ett ord, hele svaret

<img src="docs/media/trigger.gif" alt="Ordet hello og et mellomrom blir til en hel hilsen" width="100%">

En trigger er et ord og svaret som erstatter det. Den virker i nettlesere, chatter og alle andre programmer.
Du bestemmer selv om svaret skal sendes eller endres. Hver trigger som slår inn, legger én sak til telleren.

## Hurtigmeny over alle vinduer

<img src="docs/media/quick.gif" alt="Alt+Z åpner hurtigmenyen over en chat, Enter setter det valgte svaret inn" width="100%">

`Alt+Z` åpner saker, triggere, regler og overlegg oppå det du har på skjermen.
Velg et svar med piltastene og trykk `Enter`, så havner det i feltet du skrev i.

## Saker og dagens mål

<img src="docs/media/tickets.gif" alt="F6 legger til en sak: tallet, grafen og tabellen følger med" width="100%">

`F6` legger til en sak og `F7` trekker fra en, uten at du forlater chatten. Appen viser hvor langt det er til målet,
når sakene kommer inn, uken og de siste 30 dagene.

## Egne svar på et minutt

<img src="docs/media/create.gif" alt="En ny trigger med en variabel" width="100%">

Svarene kan ha variabler (`%name%`), taster (`{Enter}`), pauser og ordvalg etter kjønn.
Grunnsettet kommer fra teamet. Dine egne svar blir stående når grunnsettet oppdateres.

## Skjermbilder

| | |
|---|---|
| <img src="docs/media/home.webp" alt="Home"> **Hjem.** Dagen, uken og måneden i ett blikk | <img src="docs/media/team.webp" alt="Team"> **Team.** Roller, skift og hvem som er pålogget |
| <img src="docs/media/triggers.webp" alt="Triggers"> **Triggere.** Søk, kategorier og endring av flere samtidig | <img src="docs/media/overlays.webp" alt="Overlays"> **Overlegg.** Teller, notater og bilder oppå vinduene |
| <img src="docs/media/key-binds.webp" alt="Key binds"> **Hurtigtaster.** Hvilken som helst tast eller kombinasjon | <img src="docs/media/rules.webp" alt="FAQ"> **FAQ.** Teamets regler med søk |
| <img src="docs/media/sign-in.webp" alt="Sign in"> **Innlogging.** Et token i stedet for brukernavn og passord | <img src="docs/media/token.webp" alt="A new token"> **Tokener.** Lages av en leder og vises én gang |

<img src="docs/media/ghost.gif" alt="Spøkelset i logoen gjemmer seg for musepekeren og titter frem" width="100%">

Spøkelset er der når du trenger det, og ute av syne ellers. Prøv å peke på det.

## Slik er den bygget

Rust fra tastaturet til grensesnittet: ett språk, og de samme typene i appen, grensesnittet og serveren.

```mermaid
flowchart TB
  subgraph PC["Windows PC"]
    UI["app/ui<br>Leptos, WebAssembly"] <-->|kommandoer og tilstand| Back["app/src-tauri<br>Tauri 2"]
    Back --> Platform["crates/platform<br>tastatur, skriving, utklippstavle"]
    Back --> Core["crates/core<br>triggere, saker, team"]
  end
  Back <-->|HTTPS, token| Server["crates/server<br>axum, samme kjerne"]
```

| Mappe | Innhold |
|---|---|
| `crates/core` | All logikken, uavhengig av Windows og grensesnitt: triggere, saker, innstillinger, regler, overlegg, team og språk. De fleste testene ligger her. |
| `crates/platform` | Bare Windows: tastaturlytting, skriving, utklippstavle, DPAPI og administratorrettigheter. |
| `crates/server` | Serveren: team, tokener, grunnsettet av triggere og nye versjoner av appen. |
| `app/src-tauri` | Baksiden av appen: kommandoer, rettigheter for hvert vindu (`capabilities/`), filer og vinduer oppå andre programmer. |
| `app/ui` | Grensesnittet: sider, hurtigmeny, overlegg, grafer, bevegelse og stiler. Uten JavaScript-rammeverk. |
| `deploy` | Alt som trengs for å sette opp serveren: Docker, Caddy med HTTPS, systemd. |

Noen valg det er verdt å se på:

- **Tastaturlyttingen svarer med en gang.** Den bare bestemmer. Skrivingen går i en egen tråd, så tastaturet ikke henger. Se [`input.rs`](app/src-tauri/src/input.rs).
- **Hvert vindu har sin egen liste over kommandoer.** Et overlegg kan ikke slette noe, og en test passer på at det forblir slik. Se [`capabilities`](app/src-tauri/capabilities).
- **Ett sett med regler for roller.** Appen uten server og selve serveren kjører samme kode. Se [`team.rs`](crates/core/src/team.rs).
- **En oversettelse kan ikke glemmes.** En test sammenligner hver tekst i koden med de engelske linjene. Se [`i18n`](crates/core/src/i18n).
- **En skadet fil slettes aldri.** Den legges til side, og appen starter med det som er igjen.

## Bygg den selv

Du trenger Windows 10 eller 11, [Rust](https://rustup.rs) og WebView2 Runtime (følger med Windows 11).

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.22.3 --locked

cd app/ui && trunk build --release && cd ../..
cargo build --release -p ts-app --features custom-protocol
```

Programmet ligger i `target/release/ToolsSupport.exe`. GitHub Actions bygger den samme filen ved hver push: **Actions → build → ToolsSupport-windows**.

Tester og kontroller:

```sh
cargo test -p ts-core -p ts-app -p ts-ui -p ts-server -p ts-platform
cargo clippy --workspace -- -D warnings
```

## Første start

Du logger inn med et token. Den første lederen får sitt fra `lead.cmd`: kopier filen fra `tools/` til mappen med programmet,
skriv `lead` og svar på to spørsmål. Alle andre får token i appen: **Team → Create token**.

| Rolle | Lager tokener for | Endrer og fjerner |
|---|---|---|
| Teamleder | alle roller, også teamleder | alle unntatt seg selv |
| Skiftansvarlig | medarbeidere på eget skift | medarbeidere på eget skift |
| Medarbeider | ingen | ingen |

Uten server finnes teamet bare på én datamaskin. For et ekte team setter du opp serveren
([slik gjør du](deploy/README.no.md)) og skriver adressen i `server.txt` ved siden av programmet.

## Filformater

<details>
<summary><b>Triggere</b>: en tekstfil med én erstatning per linje</summary>

```
; [Hilsener]
:?:hei::Hei! Jeg heter %name%, hva kan jeg hjelpe deg med?
:?:vent::Jeg ser på saken nå{Enter}
```

`; [Navn]` setter kategorien for linjene under.

| Kode | Betydning |
|---|---|
| `{Enter}` | send meldingen |
| `{line}` | ny linje (Shift+Enter) |
| `{space}` | mellomrom |
| `{delay N}` | vent N millisekunder |
| `{left N}` | flytt markøren N tegn til venstre |
| `{F1}` … `{F12}` | trykk en funksjonstast |
| `{han\|hun}` | ordvalg etter kjønn |
| `%name%`, `%contact%`, `%lead%` | kontaktinfo fra innstillingene |

</details>

<details>
<summary><b>Regler</b>: en JSON-fil</summary>

```json
{
  "rules": [
    {
      "number": "1.1",
      "section": "Generelle regler",
      "subsection": "Det grunnleggende",
      "text": "Bruk navnet til kunden.",
      "exception": "",
      "note": "Kan stå tomt"
    }
  ]
}
```

Seksjoner og underseksjoner lages ut fra reglene.

</details>

## Laget av

Produktdesign, merkevare, grensesnitt, kode og server: **[Bielov Solutions](https://www.bielovsolutions.com)**, fra første skisse til lansering.

Personer, saker og tall på bildene er oppdiktet. Skrifttypen er [Onest](https://github.com/googlefonts/onest) under [SIL Open Font License](app/ui/fonts/OFL-LICENSE.txt).

## Lisens

Kildekoden kan leses, men ikke gjenbrukes. Se [LICENSE](LICENSE).
