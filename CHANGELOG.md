# Changelog

All notable changes to this project are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows [Semantic Versioning](https://semver.org/). Below 1.0, interface changes may happen in any release and are listed here.

## [Unreleased]

## [0.1.0] - 2026-12-15

### Added

- Vulkan layer (loader interface version 2) and OpenGL `LD_PRELOAD` hook (`glXSwapBuffers`, `eglSwapBuffers`) that draw an application's overlay image inside games, exported from the application's own `cdylib` with `export_layer!` (feature `layer`, Linux).
- Local IPC channel: abstract Unix socket per user with a peer uid check, `Hello` from the game, opaque `Content` and a heartbeat from the application; `server` with a `Provider` trait for the application and `client` for the game side.
- `App` names, so several applications can ship overlays built on this crate side by side.
- Crash-safe fallback: any failure, a closed connection or a missing heartbeat draws nothing while the game keeps running; the renderer runs inside `catch_unwind`.
- Demo application and layer (`examples/`), README with the Vulkan manifest and `LD_PRELOAD` instructions, and ANTI-CHEAT.md.
