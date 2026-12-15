# Anti-cheat

An overlay built on this crate runs **inside the game process**: the Vulkan loader loads the layer into every Vulkan program while its manifest is installed, and `LD_PRELOAD` loads the OpenGL hook. This is the same technique as the Steam overlay or MangoHud, and it is visible to anything that inspects the process.

## What the layer does inside the game

- It intercepts only what it needs to draw: Vulkan instance and device creation, device queues, swapchain creation (it adds the colour-attachment usage) and `vkQueuePresentKHR`, where it records one small draw on top of the image. For OpenGL it interposes `glXSwapBuffers` and `eglSwapBuffers` and returns the same hooks from `glXGetProcAddress[ARB]` and `eglGetProcAddress`.
- It does **not** read or write the game's memory, patch code, inject threads into other processes, read input, or change files in the game's folder. It starts one background thread for the IPC channel.
- It does not try to hide itself. Anti-cheat software that lists loaded modules or Vulkan layers sees it under the library and layer names you chose.

Whether a given anti-cheat accepts that is its vendor's decision, not something this crate can influence. Nothing here bypasses or evades anti-cheat, and it must not be changed to do so.

## Known to object

The games below are known to block or punish third-party code that loads into the game or draws into it. The list is the one Mumcord ships with its overlay (games stay off by default there and need an explicit, confirmed override). Each entry links the publisher's or vendor's statement, or the best public report available. Most of these games do not run on Linux at all; they are listed because the same rules apply to any hook.

| Game | Anti-cheat | What is known | Source |
| --- | --- | --- | --- |
| VALORANT | Riot Vanguard | Kernel-level anti-cheat that blocks software it considers unsafe from loading into the game and reports it. | [Riot support](https://support.riotgames.com/valorant/performance/what-is-vanguard) |
| League of Legends | Riot Vanguard | Uses Vanguard since 2024, which blocks software it considers unsafe from loading into the game. | [Riot support](https://support-leagueoflegends.riotgames.com/hc/articles/24169857932435) |
| Call of Duty (Modern Warfare II/III, Warzone, Black Ops 6) | Ricochet | Its kernel-level driver monitors software that interacts with the game; unknown programs drawing into the game risk being flagged. | [PC Gamer](https://www.pcgamer.com/au/call-of-duty-is-getting-kernel-level-anti-cheat/) |
| Counter-Strike 2, matches on FACEIT | FACEIT Anti-Cheat | Detects overlays and only allows a few known ones (Steam, NVIDIA). Valve's own matchmaking (VAC) does not forbid overlays. | [FACEIT support](https://support.faceit.com/hc/en-us/articles/9394666828188) |
| PUBG: BATTLEGROUNDS | BattlEye | Blocks third-party programs that hook into the game or change its visuals (for example ReShade). | [Massively Overpowered](https://massivelyop.com/?p=152613) |
| Apex Legends | Easy Anti-Cheat | Closes the game when it finds files or programs it cannot verify; EA support advises closing overlays when that happens. | [EA forums](https://forums.ea.com/discussions/apex-legends-technical-issues-en/untrusted-file-system/5344185) |

A game that is not listed is **not** known to be safe. Anti-cheat rules change without notice.

## Recommendations for applications

- Keep the overlay **off by default** and explain the risk before the user turns it on.
- Keep a list like the one above and leave those games off unless the user confirms.
- Offer a per-game off switch. The manifest's `disable_environment` variable (see the README) lets users opt a single game out from its launch options; removing the manifest switches the layer off for every game.
- Send only what the overlay shows. The content travels to every game that loaded the layer and asked for it, so decide per game in `Provider::connected`.

Corrections and new entries with a source are welcome as pull requests.
