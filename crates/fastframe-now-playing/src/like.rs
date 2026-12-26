//! Likes on the bus. MPRIS has nothing for them, so this is an interface of
//! its own on the player's object:
//!
//! - `Liked`, a property `(os)`: the track, as `mpris:trackid` names it, and
//!   `yes`, `no`, `unknown` (not known yet) or `unsupported`. Both are one
//!   value, so a client never takes the state of one track for another's.
//! - `SetLiked(o track, b liked)`: the wanted state, not a change of it. The
//!   answer does not wait for the service; `Liked` tells how it went.

use zbus::{fdo, interface, zvariant::OwnedObjectPath};

use crate::mpris::track_id_from_path;
use crate::{Command, Liked};

/// Where MPRIS has its objects.
pub(crate) const PATH: &str = "/org/mpris/MediaPlayer2";
const NO_TRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";

pub(crate) type State = (OwnedObjectPath, String);

pub(crate) struct Likes {
    prefix: String,
    state: State,
    send: Box<dyn Fn(Command) + Send + Sync>,
}

#[interface(name = "io.github.cosmic_ext.MediaLike1")]
impl Likes {
    #[zbus(property)]
    fn liked(&self) -> State {
        self.state.clone()
    }

    fn set_liked(&self, track: OwnedObjectPath, liked: bool) -> fdo::Result<()> {
        let track_id = track_id_from_path(&self.prefix, track.as_str())
            .ok_or_else(|| fdo::Error::InvalidArgs("not a track of this player".to_owned()))?;
        (self.send)(Command::SetLiked { track_id, liked });
        Ok(())
    }
}

/// The value of the property for a track with this object path.
pub(crate) fn state(track: Option<OwnedObjectPath>, liked: Liked) -> State {
    let liked = match (&track, liked) {
        (None, _) | (_, Liked::Unsupported) => "unsupported",
        (_, Liked::Unknown) => "unknown",
        (_, Liked::No) => "no",
        (_, Liked::Yes) => "yes",
    };
    let track = track.unwrap_or_else(|| {
        OwnedObjectPath::try_from(NO_TRACK).expect("the path is a valid one")
    });
    (track, liked.to_owned())
}

impl Likes {
    pub(crate) fn new(prefix: String, send: impl Fn(Command) + Send + Sync + 'static) -> Self {
        Self {
            prefix,
            state: state(None, Liked::Unsupported),
            send: Box::new(send),
        }
    }

    /// Tells the bus, if this is news.
    pub(crate) async fn publish(bus: &zbus::Connection, state: State) -> zbus::Result<()> {
        let likes = bus.object_server().interface::<_, Self>(PATH).await?;
        let mut this = likes.get_mut().await;
        if this.state != state {
            this.state = state;
            this.liked_changed(likes.signal_emitter()).await?;
        }
        Ok(())
    }
}
