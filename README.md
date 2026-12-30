<p align="center">
  <a href="https://www.bielovsolutions.com"><img src="docs/media/banner.webp" alt="Tools Support. One word. Full answer." width="100%"></a>
</p>

<h1 align="center">Tools Support</h1>

<p align="center">
  A Windows app for support teams. Type one short word in any program and it turns into a full answer.<br>
  It also counts tickets, keeps the daily target in sight and gives the team one place to work.
</p>

<p align="center">
  <img alt="Rust 2024" src="https://img.shields.io/badge/Rust-2024-614DE2">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-614DE2">
  <img alt="Leptos 0.8" src="https://img.shields.io/badge/Leptos-0.8-614DE2">
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-171717">
  <img alt="English and Russian" src="https://img.shields.io/badge/Languages-EN%20%7C%20RU-171717">
</p>

<p align="center">
  <b>English</b> · <a href="README.ru.md">Русский</a> · <a href="CHANGELOG.md">Changelog</a> · <a href="SECURITY.md">Security</a> · <a href="deploy/README.md">Server</a>
</p>

---

## One word, full answer

<img src="docs/media/trigger.gif" alt="The word hello and a space turn into a full greeting" width="100%">

A trigger is a word and the answer that replaces it. It works in browsers, messengers and any other program.
You decide whether to send the answer or change it. Every trigger that fires adds one ticket to the counter.

## Quick menu over any window

<img src="docs/media/quick.gif" alt="Alt+Z opens the quick menu over a chat, Enter puts the chosen answer into the reply" width="100%">

`Alt+Z` opens tickets, triggers, rules and overlays on top of whatever is on screen.
Pick an answer with the arrows, press `Enter`, and it lands in the field you were typing in.

## Tickets and the daily target

<img src="docs/media/tickets.gif" alt="F6 adds a ticket: the number, the chart and the table move together" width="100%">

`F6` adds a ticket and `F7` takes one off, without leaving the chat. The app shows how far the target is,
when tickets come in, the week and the last 30 days.

## Your own answers in a minute

<img src="docs/media/create.gif" alt="Creating a trigger with a variable" width="100%">

Answers take variables (`%name%`), keys (`{Enter}`), pauses and male or female wording.
A base set comes from the team; your own answers stay yours when the base set is updated.

## Screens

| | |
|---|---|
| <img src="docs/media/home.webp" alt="Home"> **Home.** The day, the week and the month in one look | <img src="docs/media/team.webp" alt="Team"> **Team.** Roles, shifts and who is online |
| <img src="docs/media/triggers.webp" alt="Triggers"> **Triggers.** Search, categories, bulk actions | <img src="docs/media/overlays.webp" alt="Overlays"> **Overlays.** The counter, notes and pictures on top of windows |
| <img src="docs/media/key-binds.webp" alt="Key binds"> **Key binds.** Any key or combination | <img src="docs/media/rules.webp" alt="FAQ"> **FAQ.** The rules of the team with search |
| <img src="docs/media/sign-in.webp" alt="Sign in"> **Sign-in.** A token instead of a login and password | <img src="docs/media/token.webp" alt="A new token"> **Tokens.** Made by a lead, shown once |

<img src="docs/media/ghost.gif" alt="The ghost of the logo hides from the pointer and peeks" width="100%">

The ghost is there when you need it and out of sight when you don't. Point at it.

## How it is built

Rust from the keyboard hook to the interface: one language, types shared by the app, the interface and the server.

```mermaid
flowchart LR
  subgraph PC["Windows PC"]
    UI["app/ui<br>Leptos, WebAssembly"] <-->|commands and state| Back["app/src-tauri<br>Tauri 2"]
    Back --> Platform["crates/platform<br>keyboard, typing, clipboard"]
    Back --> Core["crates/core<br>triggers, tickets, team"]
  end
  Back <-->|HTTPS, token| Server["crates/server<br>axum"]
  Server --> Core2["crates/core<br>the same team rules"]
```

| Folder | What is inside |
|---|---|
| `crates/core` | All the logic, without Windows and without windows: triggers, tickets, settings, rules, overlays, team, languages. Most tests are here. |
| `crates/platform` | Windows only: the keyboard hook, typing, the clipboard, DPAPI, administrator rights. |
| `crates/server` | The server: team, tokens, base triggers and new versions of the app. |
| `app/src-tauri` | The backend: commands, permissions of every window (`capabilities/`), files, windows on top of other programs. |
| `app/ui` | The interface: pages, the quick menu and overlays, charts, motion, styles. No JavaScript framework. |
| `deploy` | Everything to put the server online: Docker, Caddy with HTTPS, systemd. |

A few decisions worth a look:

- **The keyboard hook returns at once.** It only decides; typing runs on its own thread, so the keyboard never lags. See [`input.rs`](app/src-tauri/src/input.rs).
- **Every window has its own list of commands.** An overlay cannot delete anything, and a test keeps it that way. See [`capabilities`](app/src-tauri/capabilities).
- **One set of role rules.** The app without a server and the server itself run the same code. See [`team.rs`](crates/core/src/team.rs).
- **A translation cannot be forgotten.** A test compares every text in the code with the English lines. See [`i18n`](crates/core/src/i18n).
- **A damaged file is never erased.** It is set aside, and the app starts with what is left.

## Build it

You need Windows 10 or 11, [Rust](https://rustup.rs) and the WebView2 Runtime (part of Windows 11).

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.22.3 --locked

cd app/ui && trunk build --release && cd ../..
cargo build --release -p ts-app --features custom-protocol
```

The program is `target/release/ToolsSupport.exe`. GitHub Actions builds the same file on every push: **Actions → build → ToolsSupport-windows**.

Tests and checks:

```sh
cargo test -p ts-core -p ts-app -p ts-ui -p ts-server -p ts-platform
cargo clippy --workspace -- -D warnings
```

## First start

Sign-in is by token. The first lead gets one from `lead.cmd`: copy it from `tools/` next to the program,
type `lead` and answer two questions. Everybody else gets a token in the app: **Team → Create token**.

| Role | Creates tokens for | Changes and removes |
|---|---|---|
| Team lead | any role, team lead included | everybody but themselves |
| Shift senior | agents of their shift | agents of their shift |
| Agent | nobody | nobody |

Without a server the team lives on one computer. For a real team put the server online
([how to](deploy/README.md)) and write its address into `server.txt` next to the program.

## File formats

<details>
<summary><b>Triggers</b>: a text file, one replacement per line</summary>

```
; [Greetings]
:?:hello::Hello! My name is %name%, how can I help?
:?:wait::I am looking into it right now{Enter}
```

`; [Name]` sets the category for the lines below it.

| Token | Meaning |
|---|---|
| `{Enter}` | send the message |
| `{line}` | a new line (Shift+Enter) |
| `{space}` | a space |
| `{delay N}` | wait N milliseconds |
| `{left N}` | move the caret N characters left |
| `{F1}` … `{F12}` | press a function key |
| `{he\|she}` | male or female wording |
| `%name%`, `%contact%`, `%lead%` | contacts from the settings |

</details>

<details>
<summary><b>Rules</b>: a JSON file</summary>

```json
{
  "rules": [
    {
      "number": "1.1",
      "section": "General rules",
      "subsection": "The basics",
      "text": "Call the user by name.",
      "exception": "",
      "note": "May stay empty"
    }
  ]
}
```

Sections and subsections are made from the rules.

</details>

## Credits

Product design, brand, interface, code and server: **[Bielov Solutions](https://www.bielovsolutions.com)**, from the first sketch to the release.

People, tickets and numbers in the pictures are made up. The typeface is [Onest](https://github.com/googlefonts/onest) under the [SIL Open Font License](app/ui/fonts/OFL-LICENSE.txt).

## License

The source is open to read, not to reuse. See [LICENSE](LICENSE).
