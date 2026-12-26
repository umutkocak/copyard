//! Dragging with OLE, which Windows programs use among each other.

mod ground;
mod label;
mod offer;

use std::{cell::Cell, rc::Rc};

use windows::{
    Win32::{
        Foundation::{
            DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HMODULE, POINT, S_OK,
        },
        System::{
            LibraryLoader::GetModuleHandleW,
            Ole::{DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, DoDragDrop, IDropSource, IDropSource_Impl},
            SystemServices::{MK_LBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS},
        },
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN,
                MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, SendInput,
                VK_LBUTTON, VK_RBUTTON,
            },
            WindowsAndMessaging::{
                GetCursorPos, GetSystemMetrics, HCURSOR, LoadCursorW, SM_SWAPBUTTON, SetCursor,
            },
        },
    },
    core::{BOOL, ComObject, Error, HRESULT, PCWSTR, implement, w},
};

use self::{
    ground::{Ground, Place},
    label::Card,
    offer::Offer,
};
use super::foreground::Target;
use crate::{
    Result,
    drag::{Goods, Label, Landing},
    foreground,
};

/// The number of the arrow with a plus sign among the pictures in `ole32.dll`.
const COPY_CURSOR: PCWSTR = PCWSTR(3 as *const u16);

pub fn is_available() -> bool {
    true
}

pub fn carry(goods: Goods, label: &Label) -> Result<Landing> {
    if !is_button_down() {
        return Ok(Landing::Nowhere);
    }
    let ground = Rc::new(Ground::default());
    let below = ground.clone();
    let offer = Offer::of(goods, move || below.at(pointer()) == Place::Folder)?;
    let card =
        Card::show(label).inspect_err(|error| log::warn!("nothing hangs at the pointer: {error}")).ok();
    let source =
        ComObject::new(Source { card, ground: ground.clone(), copy: copy_cursor(), let_go: Cell::default() });
    let mut effect = DROPEFFECT_NONE;
    let result = unsafe {
        let source = source.to_interface::<IDropSource>();
        DoDragDrop(&offer, &source, DROPEFFECT_COPY, &mut effect)
    };
    match result {
        DRAGDROP_S_CANCEL => Ok(Landing::Nowhere),
        DRAGDROP_S_DROP => Ok(landing(source.let_go.get(), effect, &ground)),
        error => Err(Error::from_hresult(error).into()),
    }
}

fn landing(place: POINT, effect: DROPEFFECT, ground: &Ground) -> Landing {
    let target = Target::at(place).map(|inner| foreground::Target { inner });
    if effect != DROPEFFECT_NONE {
        return Landing::Taken(target);
    }
    match (ground.at(place), target) {
        (Place::Window, Some(target)) => {
            // The user points at the text field. Others get the paste where they have their
            // cursor, because a click may press a button.
            if ground::is_text_field(place) && pointer() == place {
                click();
            }
            Landing::Refused(target)
        }
        _ => Landing::Nowhere,
    }
}

/// Answers the questions Windows has while the mouse moves.
#[implement(IDropSource)]
struct Source {
    card: Option<Card>,
    ground: Rc<Ground>,
    copy: Option<HCURSOR>,
    /// Where the pointer was when the button came up.
    let_go: Cell<POINT>,
}

impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        let place = pointer();
        if let Some(card) = &self.card {
            card.follow(place);
        }
        let is_down = |key: MODIFIERKEYS_FLAGS| keys.0 & key.0 != 0;
        if escape.as_bool() || is_down(MK_RBUTTON) {
            return DRAGDROP_S_CANCEL;
        }
        if is_down(MK_LBUTTON) {
            return S_OK;
        }
        self.let_go.set(place);
        if self.ground.at(place) == Place::Copyard {
            return DRAGDROP_S_CANCEL;
        }
        DRAGDROP_S_DROP
    }

    fn GiveFeedback(&self, effect: DROPEFFECT) -> HRESULT {
        // Windows would show that this cannot be dropped here. But it will be pasted.
        if effect == DROPEFFECT_NONE
            && self.ground.at(pointer()) == Place::Window
            && let Some(copy) = self.copy
        {
            unsafe { SetCursor(Some(copy)) };
            return S_OK;
        }
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

fn copy_cursor() -> Option<HCURSOR> {
    unsafe {
        let ole: HMODULE = GetModuleHandleW(w!("ole32.dll")).ok()?;
        LoadCursorW(Some(ole.into()), COPY_CURSOR).ok()
    }
}

fn pointer() -> POINT {
    let mut place = POINT::default();
    let _ = unsafe { GetCursorPos(&mut place) };
    place
}

/// Left-handed users press the right one.
fn has_swapped_buttons() -> bool {
    unsafe { GetSystemMetrics(SM_SWAPBUTTON) != 0 }
}

fn is_button_down() -> bool {
    let button = if has_swapped_buttons() { VK_RBUTTON } else { VK_LBUTTON };
    // The highest bit, which makes the number negative, says that it is down.
    unsafe { GetAsyncKeyState(button.0.into()) < 0 }
}

fn click() {
    let buttons = if has_swapped_buttons() {
        [MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP]
    } else {
        [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP]
    };
    let inputs = buttons.map(|flags: MOUSE_EVENT_FLAGS| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, ..Default::default() } },
    });
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}
