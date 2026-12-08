use super::*;
use crate::views::spotify::Shelf;

#[test]
fn only_real_contexts_become_the_queue() {
    for list in [
        ListRef::Likes,
        ListRef::Playlist("p".into()),
        ListRef::SpotifyPage,
        ListRef::SpotifySaved,
        ListRef::SpotifyShelf(Shelf::Liked),
        ListRef::Local,
        ListRef::Charts,
    ] {
        assert!(list.is_context(), "{list:?}");
    }
    for list in [
        ListRef::Recent,
        ListRef::History,
        ListRef::Results,
        ListRef::SpotifyShelf(Shelf::Recent),
    ] {
        assert!(!list.is_context(), "{list:?}");
    }
}
