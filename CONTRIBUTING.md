# Contributing to Sonex

Thank you for contributing to **Sonex**!

## Development Setup

1. **Rust:** Install via [rustup.rs](https://rustup.rs).
2. **Flutter:** Install Flutter 3.27+ and run `cd sonex_app && flutter pub get`.
3. **Linux dependencies (if building on Linux):**
   ```bash
   sudo apt-get install -y libasound2-dev pkg-config libgtk-3-dev
   ```

## Before Submitting a Pull Request

Run all checks locally:

```bash
# Rust tests & FFI build
cargo test --workspace
cargo build --release -p sonex-ffi

# Flutter static analysis & widget tests
cd sonex_app
flutter analyze
flutter test
```

## Guidelines
- Keep real-time `cpal` audio callbacks lock-free and allocation-free.
- Keep `sonex_app` UI using Material/Cupertino icons rather than emojis.
- Document any wire-protocol changes in `docs/PROTOCOL.md`.
