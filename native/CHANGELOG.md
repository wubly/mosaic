## 0.7.4

- custom themes: change colours, fonts, shapes, sizes, layout and what the rail and player bar show; make one under settings → appearance, edits apply as you save
- fixed reopening mosaic mid-song with soloist restarting the song and leaving the play button loading
- fixed hearing a second of spotify's own pick before your next song when a soloist track ends
- lyrics fill word by word when lrclib knows when each word is sung; other lyrics still light up a line at a time
- spotify tries librespot first (sign in to it on the spotify account page; eq, leveling and the visualizer work with it), then soloist if you've added an api key, then the web view on windows and macos
- soloist now works on windows and macos too; mosaic downloads and updates it by itself, you only add your api key
- fixed spotify's web player starting at full volume no matter where the volume slider was
- fixed windows' media controls showing "Mosaic Spotify player" instead of the song that's playing
- fixed lyrics disappearing when you scroll past the lines around the one playing; following also waits 3 seconds after you scroll
- fixed playback cutting out briefly on audio underruns, and old crossfade fade-outs cutting off the next song
- fixed rapid seeking freezing playback
- fixed a layout problem in local files
- fixed the linux appimage's launcher permissions

## 0.7.2

- clicking the title or artist of the song playing in the player bar opens its page
- lyrics and the material you colours follow the song a spotify connect device is playing, not mosaic's own
- home is less empty: your spotify top tracks and new releases, the first youtube music home shelves and songs from this device
- fixed an issue where windows going to slepe would cause wgpu to drop the gpu device and iced would never rebuild it causing an eternal ui freeze
- adjusted way songs are played from search and home carousels
- fixed a bug where spotify would throw an error message and still play a song
- fixed youtube sometimes asking for sign in to confirm youre not a bot
-