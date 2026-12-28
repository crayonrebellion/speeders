//! Parts that only macOS needs: the menu bar and the exit.
//!
//! A full-screen window has its own space. If the game stops while that space exists, macOS must remove the space
//! of a program that is gone, and the display stops for some seconds. So the window leaves full screen before the exit.

use crate::NAME;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, ffi, msg_send, sel};
use objc2_app_kit::{
    NSAlert, NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem, NSWindow, NSWindowDidEnterFullScreenNotification, NSWindowDidExitFullScreenNotification, NSWindowStyleMask,
    NSWindowWillEnterFullScreenNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSNotificationName, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer, ns_string};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The game ends as soon as the window is not in full screen.
static QUITS: AtomicBool = AtomicBool::new(false);
/// True while the window changes to full screen. macOS ignores a second change during that time.
static ENTERS: AtomicBool = AtomicBool::new(false);

const ANSWER_LATER: usize = 2;
const TERMINATE_NOW: usize = 1;

/// The type of `applicationShouldTerminate:`.
type Answer = extern "C-unwind" fn(NonNull<AnyObject>, Sel, NonNull<AnyObject>) -> usize;

fn app() -> Option<Retained<NSApplication>> {
    MainThreadMarker::new().map(NSApplication::sharedApplication)
}

fn game_window() -> Option<Retained<NSWindow>> {
    app()?.windows().iter().find(|w| w.styleMask().contains(NSWindowStyleMask::Titled))
}

/// True while the exit waits for the window. The game must not draw then, except during a change to full screen,
/// because macOS waits for pictures during that change.
pub fn stops_drawing() -> bool {
    QUITS.load(Relaxed) && !ENTERS.load(Relaxed)
}

/// Ends the game in the same way as Command-Q. The work starts after the present event, because the window library
/// permits only one event at a time.
pub fn quit() {
    if let Some(app) = app() {
        let _: () = unsafe { msg_send![&*app, performSelector: sel!(terminate:), withObject: None::<&AnyObject>, afterDelay: 0.0f64] };
    }
}

fn finish_quit() {
    if let Some(app) = app().filter(|_| QUITS.load(Relaxed)) {
        app.replyToApplicationShouldTerminate(true);
    }
}

fn leave_full_screen() {
    if let Some(window) = game_window() {
        window.toggleFullScreen(None);
    }
}

extern "C-unwind" fn should_terminate(_: NonNull<AnyObject>, _: Sel, _: NonNull<AnyObject>) -> usize {
    let is_full = game_window().is_some_and(|w| w.styleMask().contains(NSWindowStyleMask::FullScreen));
    if QUITS.load(Relaxed) {
        return ANSWER_LATER;
    }
    if !is_full && !ENTERS.load(Relaxed) {
        return TERMINATE_NOW;
    }
    QUITS.store(true, Relaxed);
    if !ENTERS.load(Relaxed) {
        leave_full_screen();
    }
    // The game quits after 3 seconds also if macOS does not finish the change.
    let limit = RcBlock::new(|_: NonNull<NSTimer>| finish_quit());
    unsafe {
        let timer = NSTimer::timerWithTimeInterval_repeats_block(3.0, false, &limit);
        NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
    }
    ANSWER_LATER
}

fn watch(name: &'static NSNotificationName, action: fn()) {
    let block = RcBlock::new(move |_: NonNull<NSNotification>| action());
    // The observer stays until the program ends.
    std::mem::forget(unsafe { NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(Some(name), None, None, &block) });
}

/// Connects the exit to the application object, and makes the menu bar. Call it before the event loop runs.
pub fn prepare() {
    let (Some(app), Some(main)) = (app(), MainThreadMarker::new()) else { return };
    unsafe {
        watch(NSWindowWillEnterFullScreenNotification, || ENTERS.store(true, Relaxed));
        watch(NSWindowDidEnterFullScreenNotification, || {
            ENTERS.store(false, Relaxed);
            if QUITS.load(Relaxed) {
                leave_full_screen();
            }
        });
        watch(NSWindowDidExitFullScreenNotification, finish_quit);

        // The window library owns the delegate of the application, but it does not answer this question. So the game adds the answer.
        if let Some(delegate) = app.delegate() {
            let object: &AnyObject = delegate.as_ref();
            let class: *const AnyClass = object.class();
            let answer = std::mem::transmute::<Answer, Imp>(should_terminate);
            ffi::class_addMethod(class.cast_mut(), sel!(applicationShouldTerminate:), answer, c"Q@:@".as_ptr());
            // The application looks for the answers of its delegate only when it gets the delegate.
            app.setDelegate(None);
            app.setDelegate(Some(&delegate));
        }
    }
    app.setMainMenu(Some(&menu_bar(main)));
}

fn menu_bar(main: MainThreadMarker) -> Retained<NSMenu> {
    let bar = NSMenu::new(main);
    let add = |title: &str, items: &[(String, Sel, &str)]| {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(main), &NSString::from_str(title));
        for (title, action, key) in items {
            let title = NSString::from_str(title);
            let item = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(main), &title, Some(*action), &NSString::from_str(key)) };
            if *key == "f" {
                item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command | NSEventModifierFlags::Control);
            }
            menu.addItem(&item);
        }
        let holder = NSMenuItem::new(main);
        holder.setSubmenu(Some(&menu));
        bar.addItem(&holder);
    };
    add(NAME, &[
        (format!("About {NAME}"), sel!(orderFrontStandardAboutPanel:), ""),
        (format!("Hide {NAME}"), sel!(hide:), "h"),
        ("Show All".into(), sel!(unhideAllApplications:), ""),
        (format!("Quit {NAME}"), sel!(terminate:), "q"),
    ]);
    add("Window", &[
        ("Minimize".into(), sel!(performMiniaturize:), "m"),
        ("Close".into(), sel!(performClose:), "w"),
        ("Full Screen".into(), sel!(toggleFullScreen:), "f"),
    ]);
    bar
}

/// Shows a problem that stops the start of the game.
pub fn alert(text: &str) {
    if let Some(main) = MainThreadMarker::new() {
        let alert = NSAlert::new(main);
        alert.setMessageText(ns_string!("The game cannot start."));
        alert.setInformativeText(&NSString::from_str(text));
        alert.runModal();
    }
}

/// The library winit uses two private functions of macOS to blur the area behind a window. A new version of macOS can remove such functions.
/// The game does not blur this area. These empty functions take their place, so the program does not import the private ones.
#[unsafe(no_mangle)]
extern "C" fn CGSMainConnectionID() -> *mut std::ffi::c_void {
    std::ptr::null_mut()
}

#[unsafe(no_mangle)]
extern "C" fn CGSSetWindowBackgroundBlurRadius(_: *mut std::ffi::c_void, _: isize, _: i64) -> i32 {
    0
}
