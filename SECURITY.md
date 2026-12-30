# Security

Tools Support listens to the keyboard and types into other programs, so it is built to do no more than that.

## What the app does with keys

- Only the current word is kept, in memory. What you type is never written to disk or sent anywhere.
- Answers are not typed into command lines, PowerShell, the Run window, Windows search and similar programs: a trigger file from somebody else must not run a command. The list is in [`input.rs`](crates/core/src/input.rs).
- Typing stops when the active window changes. An answer is at most 2,000 characters, its pauses at most 15 seconds together.
- Contacts cannot contain commands.

## Windows and files

- Every window may call only its own commands (`app/src-tauri/capabilities`); a test guards the lists.
- Only the pages inside the program can be opened. System libraries load from system folders only.
- Files are checked for size and content. A damaged file is set aside, not erased.

## Tokens

- A token has 122 random bits from the operating system. The server and `members.json` hold only its SHA-256 digest; the app seals the token with DPAPI for the current Windows user.
- The server checks every right itself. A token that was taken away stops at once, and the app signs out within a minute.
- The first lead needs a setup code that only the owner of the server can see. The code disappears after they sign in.
- Without HTTPS a token is sent only to the same computer or the local network. Redirects are not followed.
- A wrong token gets its answer after a second. The server runs without root and writes only to its data folder. Its log says who changed what and never contains tokens.

## Good to know

- A token is a pass: whoever has it is in. If one leaks, press **New token** for that member.
- Team leads are equal and can remove each other. The owner of the server can always make a new one.
- The `.exe` is not signed, so Windows asks before the first start. Antivirus software may ask about the keyboard hook.
- Tickets and triggers on the computer are not encrypted.

## Found a hole?

Please do not open a public issue. Write to us through [bielovsolutions.com](https://www.bielovsolutions.com).
