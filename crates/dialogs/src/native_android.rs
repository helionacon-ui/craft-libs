//! Android: no rfd backend. The app registers Android's own file picker with
//! [`set_android_picker`] (it needs the app's activity, which this crate cannot reach without
//! `unsafe`); every file dialog goes to it, and its answer comes back as plain paths. Without a
//! registered picker a file dialog answers [`Answer::Unavailable`], so the service's fallback
//! chooser (an in-app panel over the file system, `ui::chooser`) answers the pick instead.
//!
//! A message box has no system dialog: a one-button box is answered with its button, anything
//! else with its safe choice (Cancel or No), so nothing is replaced or discarded without the app
//! asking in its own window.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::mpsc::Receiver;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::{Answer, Kind, MessageButtons, MessageResult, Reply, Request};

/// What the Android picker is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AndroidPick {
    /// One existing file.
    File,
    /// One or more existing files.
    Files,
    /// A folder.
    Folder,
    /// Where to write a file.
    Save,
}

/// The app's Android file picker: what to pick, the extensions (lower case, no dot; empty for
/// any) and, for Save, the name to start with. Answers on the receiver with the chosen paths,
/// empty when cancelled; `Err` says why it couldn't show (the fallback chooser shows that).
pub type AndroidPicker = Box<dyn Fn(AndroidPick, Vec<String>, Option<String>) -> Result<Receiver<Vec<PathBuf>>, String> + Send + Sync>;

static PICKER: OnceLock<AndroidPicker> = OnceLock::new();

/// Registers the app's Android file picker, once, before the first file dialog.
pub fn set_android_picker(picker: AndroidPicker) {
    let _ = PICKER.set(picker);
}

/// Whether file dialogs have a picker to show.
pub(crate) fn has_picker() -> bool {
    PICKER.get().is_some()
}

/// What [`crate::Dialogs`] keeps while a dialog is on screen: nothing on Android.
#[derive(Default)]
pub(crate) struct Shown {}

impl Shown {
    /// The system picker can't be closed from outside.
    pub(crate) fn cancel_save(&mut self) {}
}

/// Why no system dialog can open here (also [`crate::probe::known_problem`]'s answer).
pub(crate) const NO_SYSTEM_PANEL: &str = "Android has no file panel this app can show";

pub(crate) fn show<W: HasWindowHandle + HasDisplayHandle>(request: Request, _parent: Option<&W>, reply: Reply) -> Shown {
    match request {
        Request::File(dialog) => {
            let kind = match dialog.kind {
                Kind::Open { multiple: false } => AndroidPick::File,
                Kind::Open { multiple: true } => AndroidPick::Files,
                Kind::Folder => AndroidPick::Folder,
                Kind::Save => AndroidPick::Save,
            };
            let extensions: Vec<String> =
                dialog.filters.iter().flat_map(|f| f.extensions.iter().map(|e| e.trim_start_matches('.').to_ascii_lowercase())).collect();
            let picked = match PICKER.get() {
                Some(picker) => picker(kind, extensions, dialog.file_name.clone()),
                None => Err(NO_SYSTEM_PANEL.to_owned()),
            };
            match picked {
                Ok(answer) => {
                    let waited = std::thread::Builder::new().name("android-file-picker".into()).spawn(move || {
                        let paths = answer.recv().unwrap_or_default();
                        reply.send(if paths.is_empty() { Answer::Cancelled } else { Answer::Paths(paths) });
                    });
                    if let Err(e) = waited {
                        eprintln!("craft-dialogs: couldn't wait for the file picker: {e}");
                    }
                }
                Err(why) => reply.send(Answer::Unavailable(why)),
            }
        }
        Request::Message(message) => reply.send(Answer::Message(match message.buttons {
            MessageButtons::Ok | MessageButtons::OkCustom(_) => MessageResult::Ok,
            MessageButtons::YesNo => MessageResult::No,
            _ => MessageResult::Cancel,
        })),
    }
    Shown::default()
}
