//! Files that macOS asks the app to open: a double-click in Finder, or a file dropped on the icon.
//!
//! macOS does not put them on the command line. It sends the "open documents" Apple event, also when
//! it has just started the app for that file. The window library (winit 0.30) has no way to pass that on
//! and does not allow another application delegate, so this listens for the event itself.
//!
//! On other systems the file is on the command line, and there is nothing here to do.

use std::path::PathBuf;
use std::sync::Mutex;

type Waker = Box<dyn Fn() + Send>;

static WAITING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static WAKER: Mutex<Option<Waker>> = Mutex::new(None);

/// A panic elsewhere leaves the list as good as it was.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts listening. Call it on the main thread, before the window is made.
pub fn listen() {
    #[cfg(target_os = "macos")]
    events::listen();
}

/// Called when a file arrives, from any thread: to wake the window up.
pub fn on_arrival(waker: impl Fn() + Send + 'static) {
    *lock(&WAKER) = Some(Box::new(waker));
}

/// The files that arrived since the last call.
pub fn take() -> Vec<PathBuf> {
    std::mem::take(&mut lock(&WAITING))
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn arrived(path: PathBuf) {
    lock(&WAITING).push(path);
    if let Some(wake) = &*lock(&WAKER) {
        wake();
    }
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod events {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use objc2::rc::Retained;
    use objc2::{ClassType, define_class, msg_send, sel};
    use objc2_foundation::{
        NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSNotificationCenter,
        NSObject, NSString,
    };

    const fn code(name: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*name)
    }

    /// `kCoreEventClass`, `kAEOpenDocuments` and `keyDirectObject`.
    const CORE: u32 = code(b"aevt");
    const OPEN: u32 = code(b"odoc");
    const DIRECT: u32 = code(b"----");

    define_class!(
        // SAFETY: NSObject has no rules for its subclasses, and this one has no `Drop`.
        #[unsafe(super(NSObject))]
        #[name = "KSchedulingOpenDocuments"]
        struct Listener;

        impl Listener {
            #[unsafe(method(willLaunch:))]
            fn will_launch(&self, _: &NSNotification) {
                self.handle_events();
            }

            #[unsafe(method(open:reply:))]
            fn open(&self, event: &NSAppleEventDescriptor, _: &NSAppleEventDescriptor) {
                for path in paths(event) {
                    super::arrived(path);
                }
            }
        }
    );

    impl Listener {
        /// Takes the place of AppKit's own handler, which would only say that the file cannot be
        /// opened.
        fn handle_events(&self) {
            let manager = NSAppleEventManager::sharedAppleEventManager();
            // SAFETY: the types are those of the method: an object, one of its selectors with two
            // descriptors, and two four-byte codes. The manager does not keep the object alive;
            // `LISTENER` does, for as long as the app runs.
            unsafe {
                let () = msg_send![
                    &*manager,
                    setEventHandler: self,
                    andSelector: sel!(open:reply:),
                    forEventClass: CORE,
                    andEventID: OPEN,
                ];
            }
        }
    }

    thread_local! {
        static LISTENER: RefCell<Option<Retained<Listener>>> = const { RefCell::new(None) };
    }

    pub(super) fn listen() {
        // SAFETY: `new` of NSObject takes nothing and gives an object of the class.
        let listener: Retained<Listener> = unsafe { msg_send![Listener::class(), new] };
        // AppKit sets its handlers up while it starts, and the event for the file that started the
        // app comes right after: this notification is between the two.
        let name = NSString::from_str("NSApplicationWillFinishLaunchingNotification");
        // SAFETY: the selector is a method of the object that takes the notification. The object is
        // kept in `LISTENER`.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                &listener,
                sel!(willLaunch:),
                Some(&name),
                None,
            );
        }
        LISTENER.with(|l| *l.borrow_mut() = Some(listener));
    }

    /// The files an event is about.
    fn paths(event: &NSAppleEventDescriptor) -> Vec<PathBuf> {
        // SAFETY: takes a four-byte code and gives a descriptor or nil.
        let list: Option<Retained<NSAppleEventDescriptor>> =
            unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT] };
        let Some(list) = list else {
            return Vec::new();
        };
        // Numbered from 1.
        (1..=list.numberOfItems())
            .filter_map(|i| list.descriptorAtIndex(i)?.fileURLValue()?.path())
            // An accented letter comes as two characters, which would show as two.
            .map(|p| PathBuf::from(p.precomposedStringWithCanonicalMapping().to_string()))
            .collect()
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use objc2_foundation::NSURL;

        #[test]
        fn the_files_of_an_event_are_read() {
            let list = NSAppleEventDescriptor::listDescriptor();
            for (i, path) in ["/tmp/a film.ksched", "/tmp/ñandú.ksched"]
                .iter()
                .enumerate()
            {
                let url = NSURL::fileURLWithPath(&NSString::from_str(path));
                let file = NSAppleEventDescriptor::descriptorWithFileURL(&url);
                list.insertDescriptor_atIndex(&file, i as isize + 1);
            }
            // SAFETY: the types are those of the methods; a nil target is allowed.
            let event: Retained<NSAppleEventDescriptor> = unsafe {
                let none: Option<&NSAppleEventDescriptor> = None;
                let event = msg_send![
                    NSAppleEventDescriptor::class(),
                    appleEventWithEventClass: CORE,
                    eventID: OPEN,
                    targetDescriptor: none,
                    returnID: -1i16,
                    transactionID: 0i32,
                ];
                let event: Retained<NSAppleEventDescriptor> = event;
                let () = msg_send![&*event, setParamDescriptor: &*list, forKeyword: DIRECT];
                event
            };
            let found = paths(&event);
            let found: Vec<_> = found.iter().map(|p| p.to_string_lossy()).collect();
            assert_eq!(found, ["/tmp/a film.ksched", "/tmp/ñandú.ksched"]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn a_file_waits_until_it_is_taken_and_wakes_the_window() {
        arrived("early.ksched".into());
        let woken = Arc::new(AtomicUsize::new(0));
        let count = woken.clone();
        on_arrival(move || {
            count.fetch_add(1, Ordering::Relaxed);
        });
        arrived("late.ksched".into());
        assert_eq!(woken.load(Ordering::Relaxed), 1);
        assert_eq!(take(), ["early.ksched", "late.ksched"].map(PathBuf::from));
        assert!(take().is_empty());
    }
}
