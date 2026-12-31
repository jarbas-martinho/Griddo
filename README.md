<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
  <img src="docs/images/logo-light.svg" alt="Griddo" width="264">
</picture>

<br>

**Organize your iPhone Home Screen from your computer, over USB.<br>Free, open source, and nothing changes until you say yes.**

[![CI](https://github.com/jarbas-martinho/griddo/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/jarbas-martinho/griddo/actions/workflows/ci.yml)
[![MIT](https://img.shields.io/badge/license-MIT-0b7a75)](LICENSE)
![Windows, Linux, macOS](https://img.shields.io/badge/Windows%20%7C%20Linux%20%7C%20macOS-555)
[![Rust](https://img.shields.io/badge/Rust-b7410e?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Tauri 2](https://img.shields.io/badge/Tauri%202-24c8d8?logo=tauri&logoColor=white)](https://v2.tauri.app)
[![PRs](https://img.shields.io/badge/PRs-welcome-f25c05)](CONTRIBUTING.md)

**English** · [Português (Brasil)](README.pt-BR.md)

[Features](#features) · [Download](#download) · [Try it](#try-it-without-an-iphone) · [What is tested](#what-is-tested) · [Privacy](#privacy) · [Contributing](#contributing)

<img src="docs/images/en-US/demo.webp" alt="Griddo in use with a made-up iPhone: an icon is dragged to another place, a suggestion groups the apps into folders, the changes are reviewed and then applied" width="880">

</div>

> [!NOTE]
> Griddo is a test version. You can [download it](#download) and use your own iPhone, or [try it in the browser](#try-it-without-an-iphone) with a made-up one. See [what is tested](#what-is-tested) before you start.

Moving dozens of icons with one finger, one page at a time, is slow. Griddo puts every screen of your iPhone side by side on a big display. Drag things where you want them, or ask for a suggestion and adjust it. Then review the result and send it through the cable.

## Features

- **All your screens at once.** Drag and drop between pages, folders and the Dock, with undo, redo and full keyboard control.
- **Suggestions, with or without AI.** Three ready-made styles run by simple rules on your computer. Or use your own key for Claude, ChatGPT, Gemini, OpenRouter, a local model through Ollama, or any compatible service.
- **Find what you no longer use.** See idle apps with their size and last use, and choose what goes.
- **A snapshot before every change.** Griddo saves your layout to a file, never overwrites an old one, and can bring any of them back.
- **Reviewed, applied, checked.** You see every change first. After applying, Griddo reads the iPhone again and compares.
- **Tidy up your iCloud contacts.** Complete phone numbers, fix the letters of names, and move a company out of the name and into its own field. Edit a whole contact, review everything, and go back if you change your mind. This part talks to iCloud, not to the cable, and is brand new: see [what is tested](#what-is-tested).
- **Widgets made with Claude.** Griddo helps you write the request, finds the widget once you add it on the iPhone, and checks it after you apply. You paste the request into your own chat, and nothing is sent for you.
- **Photos to your computer.** Find exact duplicates, large videos and screenshots, and export the originals with every copy checked. Nothing on the iPhone is deleted or changed.
- **iPhone health.** Battery, storage and which apps grew since last time, with a history that stays off until you turn it on.
- **Made for everyone.** English and Brazilian Portuguese, light and dark, reduced motion, high contrast and labels for screen readers.

### Get a layout in one click

By routine, by topic, or with as few screens as possible. A suggestion is only a draft: keep it, change it or throw it away.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/en-US/suggestion-dark.webp">
  <img src="docs/images/en-US/suggestion-light.webp" alt="The suggested layout, with one screen of folders by topic and a summary of each screen at the side" width="880">
</picture>

### Clear out idle apps

The iPhone does not tell the computer when an app was last opened. Griddo learns it from your iPhone Storage screenshots, which show up in the window as you take them and are read by the AI you choose, or from your own answers. Apps it recognizes as banking, passwords, documents, health, messages, photos, video or notes are never suggested, and you can protect others.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/en-US/cleanup-dark.webp">
  <img src="docs/images/en-US/cleanup-light.webp" alt="A list of idle apps with their size and last use, and how much space they would free up" width="880">
</picture>

### See everything before it happens

The current screens and the new ones, side by side, with a list of what moves. The iPhone only changes after you press the button.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/en-US/review-dark.webp">
  <img src="docs/images/en-US/review-light.webp" alt="The review, with the screens as they are now, how they will look, and a list of what changes" width="880">
</picture>

## Download

Get the installer from the [releases page](https://github.com/jarbas-martinho/Griddo/releases). **Make a full iPhone backup first.**

| System | File | What else you need |
|---|---|---|
| Windows (x64) | `.exe` or `.msi` | The "Apple Devices" app from the Microsoft Store, opened at least once |
| Linux (x64) | `.deb`, `.rpm` or `.AppImage` | `usbmuxd`, which the `.deb` and the `.rpm` bring with them |
| macOS 13.3 or newer | `.dmg`, one for Apple Silicon and one for Intel | Nothing |

The installers are not signed yet, so Windows and macOS warn that they come from an unknown publisher. Each version has a `SHA256SUMS.txt` to check the file against. The details are in [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md) (in Portuguese).

## Try it without an iPhone

All you need is [Docker](https://docs.docker.com/get-started/get-docker/):

```sh
git clone https://github.com/jarbas-martinho/griddo.git
cd griddo
docker compose up --build
```

Open http://127.0.0.1:5173. The iPhones and contacts there are made up, so you can move, remove and break anything.

To build the desktop app yourself, follow [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md) (in Portuguese).

## What is tested

Griddo changes a real device, so we say exactly how far each part has been proven.

| Part | Where it has been tested |
|---|---|
| Read, apply and restore the screens | A real iPhone with iOS 27.3, on Windows 11 |
| Getting new screenshots over the cable | The same iPhone and system, in the app window |
| The app window, from connecting to restoring | Windows, Linux and macOS, by an automated script with a simulated iPhone. Also used by a person on Windows 11, with a real iPhone |
| Removing apps and the first "Trust This Computer?" | Simulated iPhone only |
| Claude widgets, photos and iPhone health | Simulated iPhone only |
| iCloud contacts | Reading a whole account, and changing and restoring one made-up contact with every kind of field, by a person in the terminal with a real account. The screens, many contacts in a row and the search with AI only with a made-up account or imitating servers |
| AI suggestions and screenshot reading | ChatGPT (OpenAI), by a person with their own key. The other providers only against servers that imitate them |

The [roadmap](docs/ROADMAP.md) (in Portuguese) lists what is missing before it stops being a test version.

## Good to know

- **Removing an app also erases its data, and that cannot be undone.** A snapshot keeps the layout, not the apps or their data.
- When a layout is applied, iOS puts apps that were only in the App Library back on the last screen. Griddo tells you which ones to expect, except for some of Apple's own.
- A widget may go back to its default settings. Griddo tries to keep them and warns you if one was reset.
- Griddo does not change the wallpaper, create widgets or touch iPhone settings.

## Privacy

There is no Griddo server and no analytics. What Griddo reads from your iPhone stays on your computer.

Contacts are optional too. Griddo enters your iCloud account only if you give it an app-specific password, which you can cancel at any time, and nothing is written without your yes. The contacts about to change are first saved to a plain file on your computer.

AI is optional and stays off until you set it up. When you use it, the names of your apps, the layout and any screenshots you send go to the provider you chose. The search for companies in contacts sends names, surnames and job titles, never phones, emails or addresses. You can read the full text of both requests before sending them. The details are in [docs/SECURITY.md](docs/SECURITY.md) (in Portuguese).

## How it works

```mermaid
flowchart LR
    ui[React interface] --> service[Rust service]
    service --> core[Core: layout and safety rules]
    service --> ai[AI, optional]
    service --> contacts[iCloud contacts, optional]
    core --> device[iPhone over USB]
    core --> simulator[Simulated iPhone]
```

Only the core can approve a change to the iPhone, and only after its checks and your yes. The simulator answers and fails like a real device, so almost everything can be developed and tested without one.

Built with [Rust](https://www.rust-lang.org), [Tauri 2](https://v2.tauri.app), [React](https://react.dev) and [idevice](https://github.com/jkcoxson/idevice), the library that talks to the iPhone. Read more in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) (in Portuguese).

## Contributing

Griddo gets better with every iPhone, system and language it meets. You do not need to know Rust to help:

| You have | You can |
|---|---|
| Ten minutes | Try the demo and [tell us what confused you](https://github.com/jarbas-martinho/griddo/issues/new/choose) |
| An iPhone and a cable | Run the [read-only test](CONTRIBUTING.md#test-with-your-iphone) and report your model and iOS version |
| An AI key | Tell us how a suggestion went with your provider |
| A screen reader, or Linux with Wayland | Go through the app and report what gets in the way |
| React or Rust | Pick something from the [roadmap](docs/ROADMAP.md) and open a pull request |

Start with [CONTRIBUTING.md](CONTRIBUTING.md). Issues and pull requests are welcome in English or Portuguese. If you like the idea, a star helps other people find it.

## Author

Created and maintained by **Jarbas Martinho** ([@jarbas-martinho](https://github.com/jarbas-martinho)), with the help of [everyone who contributes](https://github.com/jarbas-martinho/griddo/graphs/contributors).

## License

[MIT](LICENSE). The libraries, the font and the icons keep their own licenses, listed in the app under **Settings**.

Griddo is an independent project, not affiliated with or endorsed by Apple. iPhone, iOS and macOS are trademarks of Apple Inc.
