//! What the shell is asked, and how a request of the program reaches it: the program's own request type carries the
//! shell's requests as one of its variants, and the frame routes each request to the shell or to the program.

use crate::dialog::DialogId;
use crate::layout::{LayoutMode, ShellChange};
use crate::modal::ModalChange;

/// WHAT THE SHELL ITSELF IS ASKED: open or close a dialog, change the layout or how it is drawn, hold or release the
/// person's input.
///
/// A panel or a dialog asks this the same way it asks the program anything else - by returning it among its requests
/// (`A::from(request)`); the frame applies it after drawing. That is how a dialog opens another: never by drawing it.
#[derive(Clone, Debug, PartialEq)]
pub enum ShellRequest {
    /// Open the dialog; a modal one goes on top of the modal stack.
    Open(DialogId),
    /// Close the dialog; a modal one leaves the modal stack.
    Close(DialogId),
    /// Open the dialog when it is closed, close it when it is open: a second press of the menu item that opened a
    /// window closes it.
    Toggle(DialogId),
    /// Change the layout.
    Layout(ShellChange),
    /// Draw the layout fixed, or open it to be changed by hand in the window.
    LayoutMode(LayoutMode),
    /// Hold or release the person's input for a reason that is not a dialog.
    Modal(ModalChange),
}

/// Where a request goes: to the shell, or to the program.
#[derive(Clone, Debug, PartialEq)]
pub enum Route<A> {
    /// A request of the shell.
    Shell(ShellRequest),
    /// A request of the program, handed to [`crate::FrameHost::apply`] unchanged.
    Program(A),
}

/// THE REQUEST TYPE OF THE PROGRAM, as the shell needs it: it can carry a [`ShellRequest`] (so a panel can ask the
/// shell) and it says whether it is one (so the frame can route it). The program defines its own enum with a variant
/// holding a [`ShellRequest`] and implements this; the shell names nothing else of it.
pub trait ShellAsk: Sized + From<ShellRequest> {
    /// The request of the shell this carries, or the request itself when it is the program's.
    fn route(self) -> Route<Self>;
}
