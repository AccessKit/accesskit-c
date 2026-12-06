// Copyright 2026 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

use accesskit::{NodeId, Rect};
use accesskit_ios::{
    Adapter, CGPoint, QueuedEvents, SubclassingAdapter, TextPosition, TextRange, TextSelectionRect,
};
use objc2::rc::Retained;
use objc2_foundation::{CGRect, CGSize, MainThreadMarker};
use objc2_ui_kit::{UITextPosition, UITextRange};
use std::{
    ffi::{c_char, c_void},
    slice,
};

use crate::{
    ActionHandlerCallback, ActivationHandlerCallback, BoxCastPtr, CastPtr,
    DeactivationHandlerCallback, FfiActionHandler, FfiActivationHandler, FfiDeactivationHandler,
    box_from_ptr, debug_repr_from_ptr, mut_from_ptr, node_id, tree_id, tree_update_factory,
    tree_update_factory_userdata,
};

fn main_thread_marker() -> MainThreadMarker {
    MainThreadMarker::new().expect("this function must be called on the main thread")
}

fn autorelease<T: objc2::Message>(object: Retained<T>) -> *mut c_void {
    Retained::autorelease_ptr(object) as *mut c_void
}

fn into_owned<T: objc2::Message>(object: Retained<T>) -> *mut c_void {
    Retained::into_raw(object) as *mut c_void
}

pub struct ios_queued_events {
    _private: [u8; 0],
}

impl CastPtr for ios_queued_events {
    type RustType = QueuedEvents;
}

impl BoxCastPtr for ios_queued_events {}

impl ios_queued_events {
    /// Memory is also freed when calling this function.
    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_queued_events_raise(events: *mut ios_queued_events) {
        let events = box_from_ptr(events);
        events.raise();
    }
}

pub struct ios_adapter {
    _private: [u8; 0],
}

impl CastPtr for ios_adapter {
    type RustType = Adapter;
}

impl BoxCastPtr for ios_adapter {}

impl ios_adapter {
    /// This function must be called on the main thread.
    /// All handlers will always be called on the main thread.
    ///
    /// # Safety
    ///
    /// `view` must be a valid, unreleased pointer to a `UIView`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn accesskit_ios_adapter_new(
        view: *mut c_void,
        activation_handler: ActivationHandlerCallback,
        activation_handler_userdata: *mut c_void,
        action_handler: ActionHandlerCallback,
        action_handler_userdata: *mut c_void,
        deactivation_handler: DeactivationHandlerCallback,
        deactivation_handler_userdata: *mut c_void,
    ) -> *mut ios_adapter {
        let activation_handler =
            FfiActivationHandler::new(activation_handler, activation_handler_userdata);
        let action_handler = FfiActionHandler::new(action_handler, action_handler_userdata);
        let deactivation_handler =
            FfiDeactivationHandler::new(deactivation_handler, deactivation_handler_userdata);
        let adapter = unsafe {
            Adapter::new(
                view,
                activation_handler,
                action_handler,
                deactivation_handler,
            )
        };
        BoxCastPtr::to_mut_ptr(adapter)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_adapter_free(adapter: *mut ios_adapter) {
        drop(box_from_ptr(adapter));
    }

    /// You must call `accesskit_ios_queued_events_raise` on the returned pointer. It can be null if the adapter is not active.
    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_adapter_update_if_active(
        adapter: *mut ios_adapter,
        update_factory: tree_update_factory,
        update_factory_userdata: *mut c_void,
    ) -> *mut ios_queued_events {
        let update_factory = update_factory.unwrap();
        let update_factory_userdata = tree_update_factory_userdata(update_factory_userdata);
        let adapter = mut_from_ptr(adapter);
        let events =
            adapter.update_if_active(|| *box_from_ptr(update_factory(update_factory_userdata)));
        BoxCastPtr::to_nullable_mut_ptr(events)
    }

    /// Call this when the host view has just appeared on screen. If an
    /// assistive technology is running, this proactively builds the
    /// accessibility tree.
    ///
    /// You must call `accesskit_ios_queued_events_raise` on the returned pointer. It can be null if the adapter is not active.
    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_adapter_view_did_appear(
        adapter: *mut ios_adapter,
    ) -> *mut ios_queued_events {
        let adapter = mut_from_ptr(adapter);
        let events = adapter.view_did_appear();
        BoxCastPtr::to_nullable_mut_ptr(events)
    }

    /// Returns whether the view itself is an accessibility element.
    /// This corresponds to `isAccessibilityElement`.
    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_adapter_is_accessibility_element(
        adapter: *mut ios_adapter,
    ) -> bool {
        let adapter = mut_from_ptr(adapter);
        adapter.is_accessibility_element()
    }

    /// Returns a pointer to an `NSArray` of accessibility elements
    /// contained in the view. Ownership of the pointer is not transferred.
    /// This corresponds to `accessibilityElements`.
    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_adapter_accessibility_elements(
        adapter: *mut ios_adapter,
    ) -> *mut c_void {
        let adapter = mut_from_ptr(adapter);
        adapter.accessibility_elements() as *mut _
    }

    /// Returns a pointer to the accessibility element at the specified point,
    /// or null if none. Ownership of the pointer is not transferred.
    /// This corresponds to `accessibilityHitTest:withEvent:`.
    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_adapter_hit_test(
        adapter: *mut ios_adapter,
        x: f64,
        y: f64,
    ) -> *mut c_void {
        let adapter = mut_from_ptr(adapter);
        adapter.hit_test(CGPoint::new(x, y)) as *mut _
    }

    /// Tell the adapter that `view`, which has just become the first
    /// responder, is editing the given text input node, so that assistive
    /// technologies follow the text while it's edited. Call
    /// `accesskit_ios_adapter_clear_text_input_view` once editing stops.
    ///
    /// The view should be a subview of the adapter's view, with a non-zero
    /// size, and its `UITextInput` implementation must use the positions and
    /// ranges created by `accesskit_ios_text_position_new` and
    /// `accesskit_ios_text_range_new`. The adapter only keeps a weak
    /// reference to it.
    ///
    /// While it edits a password, assistive technologies read the view's
    /// `accessibilityValue`, which must then mask each UTF-16 code unit of
    /// the text.
    ///
    /// # Safety
    ///
    /// `view` must be a valid, unreleased pointer to a `UIView` that
    /// conforms to `UITextInput`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn accesskit_ios_adapter_set_text_input_view(
        adapter: *mut ios_adapter,
        view: *mut c_void,
        node_id: node_id,
        tree_id: tree_id,
    ) {
        let adapter = mut_from_ptr(adapter);
        unsafe { adapter.set_text_input_view(view, NodeId(node_id), tree_id.into()) }
    }

    /// Tell the adapter that the view passed to
    /// `accesskit_ios_adapter_set_text_input_view` stopped editing.
    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_adapter_clear_text_input_view(adapter: *mut ios_adapter) {
        let adapter = mut_from_ptr(adapter);
        adapter.clear_text_input_view()
    }

    /// Returns a pointer to an object conforming to `UITextInputTokenizer`,
    /// to return from the `tokenizer` property of `view`, the view passed to
    /// `accesskit_ios_adapter_set_text_input_view`.
    /// Ownership of the pointer is not transferred: the object is
    /// autoreleased, so retain it if you keep it.
    ///
    /// This function must be called on the main thread.
    ///
    /// # Safety
    ///
    /// `view` must be a valid, unreleased pointer to a `UIView` that
    /// conforms to `UITextInput`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn accesskit_ios_adapter_text_tokenizer(
        adapter: *mut ios_adapter,
        view: *mut c_void,
    ) -> *mut c_void {
        let adapter = mut_from_ptr(adapter);
        autorelease(unsafe { adapter.text_tokenizer(view) })
    }

    /// Move the accessibility focus from the view passed to
    /// `accesskit_ios_adapter_set_text_input_view` to the text input node it is
    /// editing. Call this from the view's
    /// `accessibilityElementDidBecomeFocused` when its
    /// `accessibilityElementIsFocused` returns `YES`.
    ///
    /// You must call `accesskit_ios_queued_events_raise` on the returned pointer. It can be null if the adapter is not active.
    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_adapter_redirect_accessibility_focus(
        adapter: *mut ios_adapter,
    ) -> *mut ios_queued_events {
        let adapter = mut_from_ptr(adapter);
        let events = adapter.redirect_accessibility_focus();
        BoxCastPtr::to_nullable_mut_ptr(events)
    }

    /// Caller must call `accesskit_string_free` with the return value.
    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_adapter_debug(adapter: *const ios_adapter) -> *mut c_char {
        debug_repr_from_ptr(adapter)
    }
}

pub struct ios_subclassing_adapter {
    _private: [u8; 0],
}

impl CastPtr for ios_subclassing_adapter {
    type RustType = SubclassingAdapter;
}

impl BoxCastPtr for ios_subclassing_adapter {}

impl ios_subclassing_adapter {
    /// All handlers will always be called on the main thread.
    ///
    /// # Safety
    ///
    /// `view` must be a valid, unreleased pointer to a `UIView`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn accesskit_ios_subclassing_adapter_new(
        view: *mut c_void,
        activation_handler: ActivationHandlerCallback,
        activation_handler_userdata: *mut c_void,
        action_handler: ActionHandlerCallback,
        action_handler_userdata: *mut c_void,
        deactivation_handler: DeactivationHandlerCallback,
        deactivation_handler_userdata: *mut c_void,
    ) -> *mut ios_subclassing_adapter {
        let activation_handler =
            FfiActivationHandler::new(activation_handler, activation_handler_userdata);
        let action_handler = FfiActionHandler::new(action_handler, action_handler_userdata);
        let deactivation_handler =
            FfiDeactivationHandler::new(deactivation_handler, deactivation_handler_userdata);
        let adapter = unsafe {
            SubclassingAdapter::new(
                view,
                activation_handler,
                action_handler,
                deactivation_handler,
            )
        };
        BoxCastPtr::to_mut_ptr(adapter)
    }

    /// All handlers will always be called on the main thread.
    ///
    /// # Safety
    ///
    /// `window` must be a valid, unreleased pointer to a `UIWindow`.
    ///
    /// # Panics
    ///
    /// This function panics if the specified window doesn't currently have
    /// a root view controller with a view.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn accesskit_ios_subclassing_adapter_for_window(
        window: *mut c_void,
        activation_handler: ActivationHandlerCallback,
        activation_handler_userdata: *mut c_void,
        action_handler: ActionHandlerCallback,
        action_handler_userdata: *mut c_void,
        deactivation_handler: DeactivationHandlerCallback,
        deactivation_handler_userdata: *mut c_void,
    ) -> *mut ios_subclassing_adapter {
        let activation_handler =
            FfiActivationHandler::new(activation_handler, activation_handler_userdata);
        let action_handler = FfiActionHandler::new(action_handler, action_handler_userdata);
        let deactivation_handler =
            FfiDeactivationHandler::new(deactivation_handler, deactivation_handler_userdata);
        let adapter = unsafe {
            SubclassingAdapter::for_window(
                window,
                activation_handler,
                action_handler,
                deactivation_handler,
            )
        };
        BoxCastPtr::to_mut_ptr(adapter)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_subclassing_adapter_free(
        adapter: *mut ios_subclassing_adapter,
    ) {
        drop(box_from_ptr(adapter));
    }

    /// You must call `accesskit_ios_queued_events_raise` on the returned pointer. It can be null if the adapter is not active.
    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_subclassing_adapter_update_if_active(
        adapter: *mut ios_subclassing_adapter,
        update_factory: tree_update_factory,
        update_factory_userdata: *mut c_void,
    ) -> *mut ios_queued_events {
        let update_factory = update_factory.unwrap();
        let update_factory_userdata = tree_update_factory_userdata(update_factory_userdata);
        let adapter = mut_from_ptr(adapter);
        let events =
            adapter.update_if_active(|| *box_from_ptr(update_factory(update_factory_userdata)));
        BoxCastPtr::to_nullable_mut_ptr(events)
    }

    /// Tell the adapter that `view`, which has just become the first
    /// responder, is editing the given text input node, so that assistive
    /// technologies follow the text while it's edited. Call
    /// `accesskit_ios_subclassing_adapter_clear_text_input_view` once editing stops.
    ///
    /// The view should be a subview of the adapter's view, with a non-zero
    /// size, and its `UITextInput` implementation must use the positions and
    /// ranges created by `accesskit_ios_text_position_new` and
    /// `accesskit_ios_text_range_new`. The adapter only keeps a weak
    /// reference to it.
    ///
    /// While it edits a password, assistive technologies read the view's
    /// `accessibilityValue`, which must then mask each UTF-16 code unit of
    /// the text.
    ///
    /// # Safety
    ///
    /// `view` must be a valid, unreleased pointer to a `UIView` that
    /// conforms to `UITextInput`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn accesskit_ios_subclassing_adapter_set_text_input_view(
        adapter: *mut ios_subclassing_adapter,
        view: *mut c_void,
        node_id: node_id,
        tree_id: tree_id,
    ) {
        let adapter = mut_from_ptr(adapter);
        unsafe { adapter.set_text_input_view(view, NodeId(node_id), tree_id.into()) }
    }

    /// Tell the adapter that the view passed to
    /// `accesskit_ios_subclassing_adapter_set_text_input_view` stopped editing.
    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_subclassing_adapter_clear_text_input_view(
        adapter: *mut ios_subclassing_adapter,
    ) {
        let adapter = mut_from_ptr(adapter);
        adapter.clear_text_input_view()
    }

    /// Returns a pointer to an object conforming to `UITextInputTokenizer`,
    /// to return from the `tokenizer` property of `view`, the view passed to
    /// `accesskit_ios_subclassing_adapter_set_text_input_view`.
    /// Ownership of the pointer is not transferred: the object is
    /// autoreleased, so retain it if you keep it.
    ///
    /// This function must be called on the main thread.
    ///
    /// # Safety
    ///
    /// `view` must be a valid, unreleased pointer to a `UIView` that
    /// conforms to `UITextInput`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn accesskit_ios_subclassing_adapter_text_tokenizer(
        adapter: *mut ios_subclassing_adapter,
        view: *mut c_void,
    ) -> *mut c_void {
        let adapter = mut_from_ptr(adapter);
        autorelease(unsafe { adapter.text_tokenizer(view) })
    }

    /// Move the accessibility focus from the view passed to
    /// `accesskit_ios_subclassing_adapter_set_text_input_view` to the text input node it is
    /// editing. Call this from the view's
    /// `accessibilityElementDidBecomeFocused` when its
    /// `accessibilityElementIsFocused` returns `YES`.
    ///
    /// You must call `accesskit_ios_queued_events_raise` on the returned pointer. It can be null if the adapter is not active.
    #[unsafe(no_mangle)]
    pub extern "C" fn accesskit_ios_subclassing_adapter_redirect_accessibility_focus(
        adapter: *mut ios_subclassing_adapter,
    ) -> *mut ios_queued_events {
        let adapter = mut_from_ptr(adapter);
        let events = adapter.redirect_accessibility_focus();
        BoxCastPtr::to_nullable_mut_ptr(events)
    }
}

/// Returns a pointer to a `UITextPosition` at the given UTF-16 index, for
/// the view passed to `accesskit_ios_adapter_set_text_input_view` or
/// `accesskit_ios_subclassing_adapter_set_text_input_view`.
/// Ownership of the pointer is transferred to the caller, who must release
/// it, for example with `CFRelease` or `__bridge_transfer`.
///
/// This function must be called on the main thread.
#[unsafe(no_mangle)]
pub extern "C" fn accesskit_ios_text_position_new(index: usize) -> *mut c_void {
    into_owned(TextPosition::new(main_thread_marker(), index))
}

/// If `position` is a `UITextPosition` returned by
/// `accesskit_ios_text_position_new` or by one of AccessKit's text ranges,
/// stores its UTF-16 index in `index` and returns true. Otherwise, returns
/// false. `position` may be null.
///
/// # Safety
///
/// `position` must be null or a valid pointer to a `UITextPosition`.
/// `index` must be a valid pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn accesskit_ios_text_position_index(
    position: *mut c_void,
    index: *mut usize,
) -> bool {
    let Some(position) = (unsafe { (position as *const UITextPosition).as_ref() }) else {
        return false;
    };
    match TextPosition::index(position) {
        Some(value) => {
            unsafe { *index = value };
            true
        }
        None => false,
    }
}

/// Returns a pointer to a `UITextRange` covering the given UTF-16 range,
/// for the view passed to `accesskit_ios_adapter_set_text_input_view` or
/// `accesskit_ios_subclassing_adapter_set_text_input_view`.
/// Ownership of the pointer is transferred to the caller, who must release
/// it, for example with `CFRelease` or `__bridge_transfer`.
///
/// This function must be called on the main thread.
#[unsafe(no_mangle)]
pub extern "C" fn accesskit_ios_text_range_new(start: usize, end: usize) -> *mut c_void {
    into_owned(TextRange::new(main_thread_marker(), start..end))
}

/// If `range` is a `UITextRange` returned by `accesskit_ios_text_range_new`,
/// stores its UTF-16 bounds in `start` and `end` and returns true.
/// Otherwise, returns false. `range` may be null.
///
/// # Safety
///
/// `range` must be null or a valid pointer to a `UITextRange`.
/// `start` and `end` must be valid pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn accesskit_ios_text_range_range(
    range: *mut c_void,
    start: *mut usize,
    end: *mut usize,
) -> bool {
    let Some(range) = (unsafe { (range as *const UITextRange).as_ref() }) else {
        return false;
    };
    match TextRange::range(range) {
        Some(value) => {
            unsafe {
                *start = value.start;
                *end = value.end;
            }
            true
        }
        None => false,
    }
}

/// Returns a pointer to an `NSArray` of `UITextSelectionRect`, to return
/// from `selectionRectsForRange:`. `rects` are the horizontal,
/// left-to-right rectangles of the selection, from its start to its end,
/// in the coordinate space of the view.
/// Ownership of the pointer is transferred to the caller, who must release
/// it, for example with `CFRelease` or `__bridge_transfer`.
///
/// This function must be called on the main thread.
///
/// # Safety
///
/// `rects` must point to `length` rectangles. It may be null if `length` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn accesskit_ios_text_selection_rects_new(
    rects: *const Rect,
    length: usize,
) -> *mut c_void {
    let rects = if length == 0 {
        Vec::new()
    } else {
        unsafe { slice::from_raw_parts(rects, length) }
            .iter()
            .map(|rect| {
                CGRect::new(
                    CGPoint::new(rect.x0, rect.y0),
                    CGSize::new(rect.width(), rect.height()),
                )
            })
            .collect()
    };
    into_owned(TextSelectionRect::array(main_thread_marker(), &rects))
}
