# Halo notes

Halo notes is the notes app that comes with [Halo](../README.md). Open it from the notch, or from its tray icon once it runs.

- Notes are plain files in a folder of your own: `Documents\Halo notes` unless you choose another. Rich documents, Markdown files, boards and small databases.
- No account, and nothing about you, what you do or crashes is sent anywhere.
- It is installed with Halo and updated only by Halo. It never looks for updates by itself.
- The notes of earlier Halo versions are copied once into the folder `Halo` of the library; the originals stay where they were.
- Sync is optional and off until you sign in. It uses `api.quiet.md`, an outside service that is not part of Halo, or a server of your own.

For now it is built for Windows only.

## Build

The program is `halo-note.exe`, a Cargo workspace of its own. On Windows, with the Rust version of `rust-toolchain.toml` and the Visual Studio C++ tools, from this folder:

```powershell
cargo build --locked --profile dist --bin halo-note   # what Halo ships: target\dist\halo-note.exe
cargo build --locked --profile quick --bin halo-note  # faster to build, for development
```

Halo's own build script does the first one and puts `halo-note.exe` in the installer. Tests: `cargo test --locked --profile quick`. Set `QUIET_MD_HOME` to a temporary folder to try a build without touching your notes. Read [CLAUDE.md](CLAUDE.md) before changing the code.

## License

Halo notes is a modified copy of an open-source app under the MIT license. Its authors neither make nor endorse Halo notes: report problems to Halo. See [LICENSE](LICENSE), [THIRD_PARTY.md](THIRD_PARTY.md) and Halo's [NOTICE](../NOTICE).
