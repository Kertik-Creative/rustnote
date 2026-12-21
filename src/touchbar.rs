use std::sync::{Mutex, OnceLock};

/// Actions triggered either from the native macOS Touch Bar (`NSTouchBar`)
/// or from the in-app Touch Bar Preview strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchBarAction {
    NewPage,
    NewSection,
    ToolText,
    ToolHeading,
    ToolTodo,
    ToolInk,
    ToolHighlighter,
    Search,
    OpenTransfer,
    Save,
    ColorPurple,
    ColorBlue,
    ColorGreen,
    ColorAmber,
    ColorRed,
}

impl TouchBarAction {
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            1 => Some(Self::NewPage),
            2 => Some(Self::NewSection),
            3 => Some(Self::ToolText),
            4 => Some(Self::ToolHeading),
            5 => Some(Self::ToolTodo),
            6 => Some(Self::ToolInk),
            7 => Some(Self::ToolHighlighter),
            8 => Some(Self::Search),
            9 => Some(Self::OpenTransfer),
            10 => Some(Self::Save),
            11 => Some(Self::ColorPurple),
            12 => Some(Self::ColorBlue),
            13 => Some(Self::ColorGreen),
            14 => Some(Self::ColorAmber),
            15 => Some(Self::ColorRed),
            _ => None,
        }
    }

    pub fn to_id(self) -> i32 {
        match self {
            Self::NewPage => 1,
            Self::NewSection => 2,
            Self::ToolText => 3,
            Self::ToolHeading => 4,
            Self::ToolTodo => 5,
            Self::ToolInk => 6,
            Self::ToolHighlighter => 7,
            Self::Search => 8,
            Self::OpenTransfer => 9,
            Self::Save => 10,
            Self::ColorPurple => 11,
            Self::ColorBlue => 12,
            Self::ColorGreen => 13,
            Self::ColorAmber => 14,
            Self::ColorRed => 15,
        }
    }

    pub fn hex_color(self) -> Option<&'static str> {
        match self {
            Self::ColorPurple => Some("#7719AA"),
            Self::ColorBlue => Some("#2563EB"),
            Self::ColorGreen => Some("#16A34A"),
            Self::ColorAmber => Some("#D97706"),
            Self::ColorRed => Some("#DC2626"),
            _ => None,
        }
    }
}

fn queue() -> &'static Mutex<Vec<TouchBarAction>> {
    static QUEUE: OnceLock<Mutex<Vec<TouchBarAction>>> = OnceLock::new();
    QUEUE.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn push_action(action: TouchBarAction) {
    if let Ok(mut q) = queue().lock() {
        q.push(action);
    }
}

pub fn drain_actions() -> Vec<TouchBarAction> {
    if let Ok(mut q) = queue().lock() {
        std::mem::take(&mut *q)
    } else {
        Vec::new()
    }
}

#[cfg(target_os = "macos")]
mod ffi {
    extern "C" {
        pub fn rustnote_touchbar_is_available() -> i32;
        pub fn rustnote_touchbar_attach(callback: extern "C" fn(i32)) -> i32;
        pub fn rustnote_touchbar_set_active_tool(tool_action_id: i32);
    }
}

#[cfg(target_os = "macos")]
extern "C" fn touchbar_trampoline(action_id: i32) {
    if let Some(action) = TouchBarAction::from_id(action_id) {
        push_action(action);
    }
}

/// Returns true if native `NSTouchBar` API is available on this platform.
pub fn is_supported() -> bool {
    #[cfg(target_os = "macos")]
    {
        unsafe { ffi::rustnote_touchbar_is_available() != 0 }
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// Attaches the native `NSTouchBar` to the active macOS application window.
/// Returns true if attached successfully.
pub fn attach() -> bool {
    #[cfg(target_os = "macos")]
    {
        unsafe { ffi::rustnote_touchbar_attach(touchbar_trampoline) != 0 }
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// Highlights the currently active tool button on the native Touch Bar.
pub fn set_active_tool(action: TouchBarAction) {
    #[cfg(target_os = "macos")]
    {
        unsafe { ffi::rustnote_touchbar_set_active_tool(action.to_id()) }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = action;
    }
}
