<div align="center">

# Allium

**A light desktop chat client for a local OpenAI-compatible server.**

<a href="README.md"><img src="https://img.shields.io/badge/lang-English-2f81f7?style=for-the-badge" alt="English"></a>
<a href="README.fr.md"><img src="https://img.shields.io/badge/lang-Fran%C3%A7ais-6e7681?style=for-the-badge" alt="Français"></a>

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4.svg)](#requirements)
[![.NET](https://img.shields.io/badge/.NET-11-512BD4.svg)](https://dotnet.microsoft.com/)
[![React](https://img.shields.io/badge/React-19-61DAFB.svg)](https://react.dev/)
[![Release](https://img.shields.io/badge/release-1.0.0-orange.svg)](/Ziad-Yousfi/allium/releases)
[![Downloads](https://img.shields.io/github/downloads/Ziad-Yousfi/allium/total.svg)](/Ziad-Yousfi/allium/releases)

</div>

Allium is an **unofficial** desktop client for [Garlic LLM](https://github.com/leonardo-alegria/garlic-llm).
It talks to a local OpenAI-compatible server (Qwen3.5-9B, Ternary Bonsai 2.5 27B) and keeps all history on your computer.

Allium is not an official Garlic LLM project.

## Why Allium

- **Light**: about 5 MB for the app. WebView2 is already in Windows 11.
- **Local**: chats stay in a SQLite file on your disk. No account, no cloud.
- **Fast**: the window pauses its web page when you minimize it (166 MB → 1.8 MB).[[1]](#note-1)

## Stack

- **.NET 11 + WPF + WebView2**: the window.
- **React 19 + TypeScript + Vite**: the interface.
- **SQLite**: the local history.

## Features

- **Sidebar**: chats grouped by date, search, new chat, delete. The arrow collapses it to a thin icon rail, and Allium remembers the choice.
- **Chat**: persistent history, live answer, Markdown, copy button.
- **Model**: menu in the top right corner, set per chat. The list comes from the server.
- **Title**: click the title to rename the chat.
- **Themes**: six colors (Emerald, Ocean, Violet, Amber, Rose, Slate).
- **Settings**: theme, server address, API key, default model.
- **Memory**: a minimized window pauses its page.
- **Updates**: **Settings** has a button that checks GitHub. If a newer version exists, it downloads the installer and starts it.

## Requirements

- Windows 10 1809 or later, or Windows 11.
- WebView2 runtime. Windows 11 has it already.
- An OpenAI-compatible server. The default address is `http://127.0.0.1:8080/v1`.

## Install

1. Open the [releases page](/Ziad-Yousfi/allium/releases).
2. Download `Allium-Setup-1.0.0.exe`.
3. Run it. The installer needs no admin rights and installs in `%LOCALAPPDATA%\Programs\Allium`.
4. Open **Settings** and enter your server address and API key.

The app is self-contained: you do not install .NET.

## Run from source

Double-click `execute-bat.bat`. The first run builds the app alone.

To rebuild after a code change: `build-app.bat`.

## Data

- SQLite database: `%APPDATA%\Allium\allium_chats.db` (tables `chats` and `messages`).
- Settings: `%APPDATA%\Allium\config.json` (theme and API key).
- On first start, Allium takes the old database and the old settings if they exist.
- To start from zero: close the app and delete `%APPDATA%\Allium`.

## API key and Git

No key is in the code. You enter it once in **Settings**. It stays in `%APPDATA%\Allium\config.json`, outside the project.

`.gitignore` excludes `config.json`, `.env` and `*.db` files. The repository holds no key and no chat.

For the terminal chat, the key comes from the same `config.json`, or from the `GARLIC_API_KEY` and `GARLIC_BASE_URL` variables.

## Development

```bat
npm install
npm run build
dotnet publish desktop\Allium.csproj -c Release -r win-x64 --self-contained false -o desktop\publish
```

Preview the interface in a browser (demo data): `npm run dev`.

Check the engine without a window:

```bat
desktop\publish\Allium.exe --selftest
:: result: %APPDATA%\Allium\selftest.log
```

## Build the installer

```bat
build-setup.bat
```

Result: `installer\output\Allium-Setup-1.0.0.exe` (about 47 MB).

- The app is published self-contained: the user installs no .NET.
- Per-user install, no admin rights, in `%LOCALAPPDATA%\Programs\Allium`.
- Start menu shortcut, optional desktop shortcut.
- Windows uninstall, with the choice to keep or delete the chats.

You need only WebView2, already in Windows 11. If Inno Setup is missing: `winget install JRSoftware.InnoSetup`.

To change the version, edit `MyAppVersion` in `installer\Allium.iss`.

## Terminal chat

`allium_chat.py` is still available for command line chat.

## License

MIT. See [LICENSE](LICENSE).

---

<a id="note-1"></a>[1] Measured with Task Manager on Windows 11, window minimized, one chat open.
