# Contributing

Thanks for helping. Issues and pull requests can be in English or Spanish.

- **Bugs and ideas:** [open an issue](https://github.com/crazyro6/rl-match-pulse/issues/new/choose).
- **Code:** for anything bigger than a small fix, open an issue first so we agree on it.

## Working on the code

Setup, commands and layout are in [Development](README.md#development). Before a pull request:

- `npm test` and `npm run lint`, and `cargo test` in the crates you touched (`--lib` in `src-tauri/`).
- Code comments are in Spanish. UI text goes in both English and Spanish (`src/i18n.js`).
- Performance is a feature: no continuous animations and no GPU use.
- The overlay never touches the game process.
- Never commit tokens or keys.

If you change the README, say so in the pull request: the translations are in `docs/readme/`.
