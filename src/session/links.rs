use crate::terminal::LinkTarget;
use gtk::gio;
use gtk::prelude::*;

pub(super) fn open_link_target(widget: &gtk::Widget, target: &LinkTarget) {
    let parent = widget.root().and_downcast::<gtk::Window>();
    match target {
        LinkTarget::Uri(uri) => {
            let launcher = gtk::UriLauncher::new(uri);
            launcher.launch(parent.as_ref(), None::<&gio::Cancellable>, |result| {
                if let Err(err) = result {
                    eprintln!("failed to open URI: {err}");
                }
            });
        }
        LinkTarget::FilePath { path, .. } => {
            let file = gio::File::for_path(path);
            let launcher = gtk::FileLauncher::new(Some(&file));
            launcher.launch(parent.as_ref(), None::<&gio::Cancellable>, |result| {
                if let Err(err) = result {
                    eprintln!("failed to open file: {err}");
                }
            });
        }
    }
}
