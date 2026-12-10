//! Android: there is no system file panel an app without Java code can show and wait on, so every
//! file dialog answers [`Answer::Unavailable`] and the service's fallback chooser (an in-app panel
//! over the file system, `ui::chooser`) answers the pick instead; [`crate::probe::known_problem`]
//! says so from the start, so the chooser opens at once. A message box has no system dialog either:
//! a one-button box is answered with its button, anything else with its safe choice (Cancel or No),
//! so nothing is replaced or discarded without the app asking in its own window.

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::{Answer, MessageButtons, MessageResult, Reply, Request};

/// What [`crate::Dialogs`] keeps while a dialog is on screen: nothing on Android.
#[derive(Default)]
pub(crate) struct Shown {}

impl Shown {
    /// No system dialog to close.
    pub(crate) fn cancel_save(&mut self) {}
}

/// Why no system dialog can open here (also [`crate::probe::known_problem`]'s answer).
pub(crate) const NO_SYSTEM_PANEL: &str = "Android has no file panel this app can show";

pub(crate) fn show<W: HasWindowHandle + HasDisplayHandle>(request: Request, _parent: Option<&W>, reply: Reply) -> Shown {
    let answer = match request {
        Request::File(_) => Answer::Unavailable(NO_SYSTEM_PANEL.to_owned()),
        Request::Message(message) => Answer::Message(match message.buttons {
            MessageButtons::Ok | MessageButtons::OkCustom(_) => MessageResult::Ok,
            MessageButtons::YesNo => MessageResult::No,
            _ => MessageResult::Cancel,
        }),
    };
    reply.send(answer);
    Shown::default()
}
