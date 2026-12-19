# Third-party notices

Alara's source is licensed under GPL-2.0-or-later. See `LICENSE` and `LICENSE-GPL-3.0`. The portable distribution includes the FFmpeg build offered under GPL-3.0-or-later.

- The Rust dependency list and license copies are in [licenses/Rust-dependencies.md](licenses/Rust-dependencies.md) and `licenses/rust/`. This includes egui's bundled Hack, Ubuntu, Noto Emoji, and Emoji Icon fonts and their notices.
- The Windows playback runtime comes from the MSYS2 UCRT64 repository. [licenses/Windows-runtime.json](licenses/Windows-runtime.json) lists package versions, licenses, binary checksums, source archives, and the shipped DLLs. The portable release includes the runtime packages' notices under `licenses/runtime/`.
- The equivalent source downloads for the portable distribution include the application source archive and the MSYS2 runtime source archives. The latter contain upstream source, packaging recipes, and MSYS2 patches. The manifest also records the upstream MSYS2 download URLs for the matching versions. [MSYS2 package repository](https://repo.msys2.org/mingw/sources/)
- Linux builds dynamically load the libmpv version supplied by the host. Consult the installed distribution package for that libmpv and FFmpeg build's license and source.

- The bundled ffmpeg.exe comes from the same MSYS2 FFmpeg 9.1-2 archive as the FFmpeg DLLs. Its checksum is checked by build-windows.ps1.
- The optional AI pack contains [Whisper.cpp v1.9.2](https://github.com/ggml-org/whisper.cpp/releases/tag/v1.9.2) and the [Tiny model](https://huggingface.co/ggerganov/whisper.cpp). See licenses/whisper.cpp.txt and licenses/whisper-models.txt.
- The optional BitTorrent pack uses the [Python 3.12.10 embedded distribution](https://www.python.org/downloads/release/python-31210/) and [libtorrent 2.1.3](https://pypi.org/project/libtorrent/2.1.3/). The pack retains the upstream notices.
