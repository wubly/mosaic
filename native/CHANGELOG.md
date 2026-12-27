## Unreleased

- spotify on windows and macos tries librespot first once you sign in to it on the spotify account page (eq, leveling and the visualizer work with it) and falls back to the web view when spotify refuses it
- spotify settings: pick soloist instead of the web view as the fallback; mosaic downloads and updates it by itself, you only add your api key
- fixed spotify's web player starting at full volume no matter where the volume slider was
- fixed windows' media controls showing "Mosaic Spotify player" instead of the song that's playing

## 0.7.2

- clicking the title or artist of the song playing in the player bar opens its page
- lyrics and the material you colours follow the song a spotify connect device is playing, not mosaic's own
- home is less empty: your spotify top tracks and new releases, the first youtube music home shelves and songs from this device
- fixed an issue where windows going to slepe would cause wgpu to drop the gpu device and iced would never rebuild it causing an eternal ui freeze
- adjusted way songs are played from search and home carousels
- fixed a bug where spotify would throw an error message and still play a song
- fixed youtube sometimes asking for sign in to confirm youre not a bot
-