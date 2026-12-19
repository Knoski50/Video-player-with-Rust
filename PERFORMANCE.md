# Verification and limitations

Alara was built with locked dependencies for Linux and Windows x64. Native playback and the startup sequence were tested on Debian 13 using libmpv 0.40, an X11 virtual display, Mesa llvmpipe, and a PulseAudio virtual sink.

## Alara menu verification

Linux release tests exercised the A menu, inactivity dismissal, Settings placement, volume display, repeat, A–B points, mono routing, both frame shortcuts, End and restart, recording a local MP4 clip and saving the wallpaper PNG. FLAC playback rendered spectrum bars, waveform and spectrogram, then continued with the visualization off. The Windows wallpaper API and Explorer icon display still need a native Windows test.

## Sound and tools verification

Linux release tests exercised EQ presets, bypass and restore, saving custom audio settings, combined audio and picture filters, MP3 export, playback shortcuts, overlays and reduced motion. The combined audio graph converted mono input to stereo output through the PulseAudio test sink. This verifies processing and output negotiation, not subjective sound quality.

A generated MKV torrent was served to Alara from a verified local cache. Playback and a seek succeeded. A second test used isolated loopback peers and validated out-of-order byte ranges during download at roughly 5%, 18% and 27% complete. No public swarm was used. Native Windows operation of the companion, device selection and GPU filters has not been tested. The earlier idle measurements below exclude active effects, conversion and P2P.

## Glass interface verification

The updated Linux release was run on an X11 virtual display. The playback controls began fading about 2.5 seconds after the last pointer movement in the sampled run, and returned on the next movement. Playback overlays and Settings use 200 ms transitions. Popups use 180 ms. Hover, timeline expansion and play/pause transitions use 150 ms. Press and volume changes use 120 ms. Dragging the volume slider tracks the pointer directly. Signed seek indicators last 200 ms. The transitions only request animation repaints while their values change. The glass surfaces use translucent geometry, edge gradients and shadows.

The native playback test exercised play and pause, both 10-second buttons, dragging the timeline, the existing 5-second hotkey, volume and mute, subtitles, audio selection, speed and context menus, fullscreen, and screenshot capture. A playlist overlay left the underlying video geometry unchanged. Linux frame sampling verified the launch dissolve and Settings transition with motion enabled and immediate changes with Reduce motion enabled. The Windows system preference requires a native Windows test. The static mark appeared only when enabled. Playback position and settings were verified after exit.

## Launch behavior

The logo uses an existing texture. One paint callback requests a follow-up frame and engine completion wakes the UI. The 180 ms dissolve starts when the app is ready and requests frames only during the transition. Idle CPU ticks stayed unchanged during a one-second sample on the empty player.

## Earlier release measurements

| Linux measurement | Result in the test environment |
|---|---:|
| Idle process RSS | 111 MiB |
| Idle CPU over five seconds | 0.0% of one logical CPU |

Native tests also verified the 256×256 window icon, H.264 rendering, automatic SRT detection, disappearing controls, pause, seek, mute, PNG capture, and resume. The earlier playback validation covered VP9 to FLAC playlist advance, 4K HEVC decode, audio-track switching, and rejection of direct and M3U HTTP references.

The Windows archive was cross-compiled and checked for the x64 GUI executable, all ten PE icon resources, Alara version metadata, libmpv, and the recursive non-system DLL import set. Windows shell and taskbar appearance, DPI scaling, native playback, GPU decoding, and performance on the target hardware require a Windows test machine. The build is unsigned. Save settings from an extracted folder that your account can modify.
