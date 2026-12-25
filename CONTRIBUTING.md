# Contributing to Griddo

Thank you for helping. Issues and pull requests are welcome in English or Portuguese (*pode escrever em português*).

## Never share data from a real iPhone

Snapshots, screenshots, app lists, device names and identifiers are personal data. Do not put them in an issue, a commit or a test. To show a problem, use the made-up iPhone of the demo.

## Report a problem or an idea

[Open an issue](https://github.com/jarbas-martinho/griddo/issues/new/choose) and pick a form. For a security problem, follow [docs/SECURITY.md](docs/SECURITY.md#como-relatar-uma-falha) instead, and do not describe it in public.

## Test with your iPhone

So far Griddo has met one real iPhone, with iOS 27.3. Other models and versions are very welcome. This test **only reads**. It needs [Rust and the system packages](docs/DEPLOYMENT.md#direto-no-computador), and an iPhone that is plugged in, unlocked and already trusts the computer:

```sh
cargo test -p griddo-device --test real_iphone -- --ignored --nocapture reads_everything
```

It shows times, counts, the iOS version, the model, the battery and the storage, and no names. Report the iPhone model, the iOS version, your system and whether it passed.

Applying a layout or removing apps changes the iPhone. Only do that on your own device and after a full backup.

## Change the code

1. For anything bigger than a small fix, open an issue first, so nobody works twice.
2. Run the interface with simulated iPhones: `docker compose up --build`, then open http://127.0.0.1:5173. A change in `apps/desktop/src` shows at once.
3. Read [CLAUDE.md](CLAUDE.md). It has the safety rules, the commands and where each thing lives, for people and for coding assistants.
4. Write the test first. New iPhone behavior becomes a fault of the simulator before it becomes a fix.
5. Run the same Linux checks as the CI, except for the installers: `docker build --target checks .`
6. Open the pull request, say what you tested and where, and update the documents it affects.

Code, comments and commits are in English. The documents in `docs` are in Brazilian Portuguese: if you do not write it, describe the change in the pull request and we will do that part. Texts of the interface go in both `apps/desktop/src/i18n/pt-BR.json` and `en-US.json`.

## Where help matters most

The [roadmap](docs/ROADMAP.md) has the full list, in Portuguese. These are good places to start:

- Other iPhone models and iOS versions
- A real conversation with each AI provider
- A screen reader, on any system
- Linux with Wayland
- Reading iPhone Storage screenshots on the computer itself, without AI

By contributing, you agree that your work is released under the [MIT license](LICENSE).
