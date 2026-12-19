# Changelog

## v0.2.0

- Install with **Alara-Setup.exe** or extract the portable **Alara-Windows-x64.zip**. Both builds are unsigned. The installer offers a desktop shortcut and Open with registration.
- Use **Settings → Extensions** for optional components and opt-in update checks.
- Use **Subtitles → Auto CC** to transcribe local files or translate speech to English. Captions attach after processing. The player saves SRT and VTT copies.
- Download **Alara-AI-Captions.zip** or **Alara-Torrent-Extension.zip** for offline installation. Extract beside alara.exe. Torrent playback shares pieces and exposes your IP to peers until you close the stream window.
- See the [setup guide](https://github.com/Knoski50/Video-player-with-Rust/blob/v0.2.0/README.md) for instructions and the [runtime manifest](https://github.com/Knoski50/Video-player-with-Rust/blob/v0.2.0/licenses/Windows-runtime.json) for corresponding MSYS2 source downloads.

## v0.1.0

First public Alara release for Windows x64.

- Play local media in a Rust desktop player with libmpv, FFmpeg, hardware decoding where available, floating controls and reduced motion.
- Use the A menu for repeat, A–B looping, clip recording, wallpaper frames, stereo output and three music visualizations.
- Tune sound with a ten-band equalizer, 20 presets, dynamics, pitch, stereo and spatial effects.
- Adjust video and subtitles, add external audio, save playlists and bookmarks, step through frames and convert local media.
- Stream a .torrent file with the optional Python companion. Peers can see your IP address and receive pieces until the player window closes.

### Installation and limitations

Extract the entire Windows ZIP and run `alara.exe` from a writable folder. Keep the DLLs beside the executable. The build is unsigned. The optional torrent launcher requires the separate setup in README.md.

The Windows release was cross-compiled and its runtime dependencies checked. Playback and interaction tests ran on Linux. Native Windows playback, wallpaper changes, GPU behavior and public torrent swarms remain unverified.

The GPL source for Alara is in this tag. The matching MSYS2 source packages and their direct download URLs are listed in [the runtime manifest](https://github.com/Knoski50/Video-player-with-Rust/blob/v0.1.0/licenses/Windows-runtime.json).
