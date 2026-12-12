//! iPhone and iPad: Apple's Files picker in "choose a folder" mode, for
//! "Choose existing folder…" (the dialog plugin can only pick files on iOS).
//! The chosen folder comes back as a file:// URL; `to_path` then opens its
//! security-scoped access and keeps a bookmark, like for picked files.

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSURL};
use objc2_ui_kit::{UIDocumentPickerDelegate, UIDocumentPickerViewController, UIViewController};
use objc2_uniform_type_identifiers::UTTypeFolder;
use std::cell::RefCell;
use std::sync::mpsc::Sender;

pub struct Ivars {
    tx: RefCell<Option<Sender<Option<String>>>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UIDocumentPickerDelegate for Delegate {
        #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
        fn did_pick(&self, _picker: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
            let url = urls.firstObject().and_then(|u| u.absoluteString()).map(|s| s.to_string());
            self.finish(url);
        }

        #[unsafe(method(documentPickerWasCancelled:))]
        fn cancelled(&self, _picker: &UIDocumentPickerViewController) {
            self.finish(None);
        }
    }
);

impl Delegate {
    fn new(mtm: MainThreadMarker, tx: Sender<Option<String>>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars { tx: RefCell::new(Some(tx)) });
        unsafe { msg_send![super(this), init] }
    }

    fn finish(&self, url: Option<String>) {
        if let Some(tx) = self.ivars().tx.borrow_mut().take() {
            let _ = tx.send(url);
        }
    }
}

thread_local! {
    // The picker only keeps a weak reference to its delegate.
    static DELEGATE: RefCell<Option<Retained<Delegate>>> = const { RefCell::new(None) };
}

/// Shows the folder picker over `vc` (the app's view controller). Must run on
/// the main thread. The chosen folder's file:// URL, or None, goes to `tx`.
pub fn present(vc: *mut std::ffi::c_void, tx: Sender<Option<String>>) {
    let Some(mtm) = MainThreadMarker::new() else {
        let _ = tx.send(None);
        return;
    };
    if vc.is_null() {
        let _ = tx.send(None);
        return;
    }
    let vc: &UIViewController = unsafe { &*(vc as *const UIViewController) };
    let types = NSArray::from_slice(&[unsafe { UTTypeFolder }]);
    let picker =
        UIDocumentPickerViewController::initForOpeningContentTypes(UIDocumentPickerViewController::alloc(mtm), &types);
    let delegate = Delegate::new(mtm, tx);
    picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    DELEGATE.with(|d| *d.borrow_mut() = Some(delegate));
    vc.presentViewController_animated_completion(&picker, true, None);
}
