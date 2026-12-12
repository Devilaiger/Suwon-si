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
            "volume_off" => "<path d='M11 5 6 9H2v6h4l5 4z'/><path d='m22 9-6 6 M16 9l6 6'/>",
            "reply" => "<path d='M9 14 4 9l5-5'/><path d='M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5v0a5.5 5.5 0 0 1-5.5 5.5H11'/>",
            "copy" => "<rect x='9' y='9' width='13' height='13' rx='2'/><path d='M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1'/>",
            "refresh" => "<path d='M21 12a9 9 0 1 1-2.64-6.36'/><path d='M21 3v6h-6'/>",
            "edit" => "<path d='M12 20h9'/><path d='M16.5 3.5a2.12 2.12 0 1 1 3 3L7 19l-4 1 1-4Z'/>",
            "thread" => "<path d='M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z'/>",
            "moon" => "<path d='M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z'/>",
            "sun" => "<circle cx='12' cy='12' r='4'/><path d='M12 2v2 M12 20v2 M4.93 4.93l1.41 1.41 M17.66 17.66l1.41 1.41 M2 12h2 M20 12h2 M6.34 17.66l-1.41 1.41 M19.07 4.93l-1.41 1.41'/>",
            "sparkles" => "<path d='m12 3-1.9 5.8a2 2 0 0 1-1.3 1.3L3 12l5.8 1.9a2 2 0 0 1 1.3 1.3L12 21l1.9-5.8a2 2 0 0 1 1.3-1.3L21 12l-5.8-1.9a2 2 0 0 1-1.3-1.3Z'/>",
            "sparkles_cluster" => "<path d='M9.5 3.5 8.1 7.6a1.5 1.5 0 0 1-.9.9L3 10l4.2 1.4a1.5 1.5 0 0 1 .9.9L9.5 16.5l1.4-4.2a1.5 1.5 0 0 1 .9-.9L16 10l-4.2-1.5a1.5 1.5 0 0 1-.9-.9Z'/><path d='M18.5 4v4 M16.5 6h4 M18 14.5l-.8 2.2-2.2.8 2.2.8.8 2.2.8-2.2 2.2-.8-2.2-.8Z'/>",
            "compare" => "<path d='M3 12h6 M15 12h6 M6.5 9 9.5 12l-3 3 M17.5 9l-3 3 3 3'/>",
            "palette" => "<circle cx='13.5' cy='6.5' r='.5' fill='black'/><circle cx='17.5' cy='10.5' r='.5' fill='black'/><circle cx='8.5' cy='7.5' r='.5' fill='black'/><circle cx='6.5' cy='12.5' r='.5' fill='black'/><path d='M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.93 0 1.65-.75 1.65-1.69 0-.43-.18-.83-.44-1.12-.29-.29-.44-.65-.44-1.12a1.64 1.64 0 0 1 1.67-1.67h2c3.05 0 5.56-2.5 5.56-5.55C22 6.01 17.52 2 12 2Z'/>",
            "book" => "<path d='M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1 0-5H20'/>",
            "code" => "<path d='m16 18 6-6-6-6'/><path d='m8 6-6 6 6 6'/>",
            "compass" => "<circle cx='12' cy='12' r='10'/><polygon points='16.24 7.76 14.12 14.12 7.76 16.24 9.88 9.88 16.24 7.76'/>",
            "layers" => "<path d='m12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z'/><path d='m2 12 8.58 3.91a2 2 0 0 0 1.66 0L22 12'/><path d='m2 17 8.58 3.91a2 2 0 0 0 1.66 0L22 17'/>",
            "trash" => "<path d='M3 6h18'/><path d='M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6'/><path d='M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2'/>",
            "pin" => "<path d='M12 17v5'/><path d='M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z'/>",
            "filter" => "<polygon points='22 3 2 3 10 12.46 10 19 14 21 14 12.46 22 3'/>",
            "file" => "<path d='M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z'/><path d='M14 2v4a2 2 0 0 0 2 2h4'/>",
            "history" => "<path d='M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8'/><path d='M3 3v5h5'/><path d='M12 7v5l4 2'/>",
            "panel_right" => "<rect width='18' height='18' x='3' y='3' rx='2'/><path d='M15 3v18'/>",
            "chevron_left" => "<path d='m15 18-6-6 6-6'/>",
            "chevron_right" => "<path d='m9 18 6-6-6-6'/>",
            "menu" => "<path d='M4 6h16 M4 12h16 M4 18h16'/>",
            "stop" => "<rect width='12' height='12' x='6' y='6' rx='2'/>",
            "close" => "<path d='M18 6 6 18 M6 6l12 12'/>",
            "chevron_up" => "<path d='m18 15-6-6-6 6'/>",
            "folder" => "<path d='M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z'/>",
            "shield" => "<path d='M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z'/>",
            "eye" => "<path d='M2 12s3-7 10-7 10 7 10 7-3 7-10 7-10-7-10-7Z'/><circle cx='12' cy='12' r='3'/>",
            "check" => "<path d='M20 6 9 17l-5-5'/>",
            "hash" => "<line x1='4' y1='9' x2='20' y2='9'/><line x1='4' y1='15' x2='20' y2='15'/><line x1='10' y1='3' x2='8' y2='21'/><line x1='16' y1='3' x2='14' y2='21'/>",
            "rocket" => "<path d='M4.5 16.5c-1.5 1.26-2 5-2 5s3.74-.5 5-2c.71-.84.7-2.13-.09-2.91a2.18 2.18 0 0 0-2.91-.09Z'/><path d='m12 15-3-3a22 22 0 0 1 2-3.95A12.88 12.88 0 0 1 22 2c0 2.72-.78 7.5-6 11a22.35 22.35 0 0 1-4 2Z'/><path d='M9 12H4s.55-3.03 2-4c1.62-1.08 5 0 5 0'/><path d='M12 15v5s3.03-.55 4-2c1.08-1.62 0-5 0-5'/>",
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
