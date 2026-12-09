//! Embedded monochrome controls. All use a 24px viewbox and 1.75px rounded strokes.
use gpui::{prelude::*, *};
use std::borrow::Cow;

pub struct ControlAssets;
impl AssetSource for ControlAssets {
    fn load(&self, name: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let paths = match name {
            "search" => "<circle cx='10.5' cy='10.5' r='6.5'/><path d='m16 16 5 5'/>",
            "inbox" => "<path d='M4 4h16v16H4z M4 14h5l2 3h2l2-3h5'/>",
            "bookmark" => "<path d='M6 3h12v18l-6-4-6 4z'/>",
            "settings" => "<path d='M4 7h16 M4 17h16'/><circle cx='9' cy='7' r='3'/><circle cx='15' cy='17' r='3'/>",
            "plus" => "<path d='M12 4v16 M4 12h16'/>",
            "attach" => "<path d='m8 13 7-7a3 3 0 0 1 4 4l-9 9a5 5 0 0 1-7-7l9-9 M6 15l9-9'/>",
            "mention" => "<circle cx='11' cy='12' r='4'/><path d='M15 8v7c0 3 7 3 7-3a10 10 0 1 0-5 8'/>",
            "voice" => "<rect x='9' y='3' width='6' height='12' rx='3'/><path d='M6 11v2a6 6 0 0 0 12 0v-2 M12 19v3 M8 22h8'/>",
            "clock" => "<circle cx='12' cy='12' r='9'/><path d='M12 7v5l3 2'/>",
            "send" => "<path d='M12 20V4 M5 11l7-7 7 7'/>",
            "more" => "<circle cx='5' cy='12' r='1'/><circle cx='12' cy='12' r='1'/><circle cx='19' cy='12' r='1'/>",
            "cube" => "<path d='M12 3 4 7.5v9L12 21l8-4.5v-9L12 3z M12 12l8-4.5 M12 12v9 M12 12L4 7.5'/>",
            "chevron_down" => "<path d='m6 9 6 6 6-6'/>",
            "emoji_face" => "<circle cx='12' cy='12' r='9'/><path d='M8 14s1.5 2 4 2 4-2 4-2'/><path d='M9 9h.01 M15 9h.01'/>",
            _ => return Ok(None),
        };
        Ok(Some(Cow::Owned(format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='black' stroke-width='1.75' stroke-linecap='round' stroke-linejoin='round'>{paths}</svg>").into_bytes())))
    }
    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> { Ok(Vec::new()) }
}

pub fn control_icon(name: &'static str) -> Svg {
    // GPUI 0.2.2 Svg::paint requires explicit ink instead of inherited text color.
    svg().path(name).size(px(16.)).flex_shrink_0().text_color(rgb(crate::theme::INK_SECONDARY()))
}
