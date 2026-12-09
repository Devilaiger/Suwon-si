use gpui::{point, px, Bounds, Corner, Pixels, Point, Size};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OverlayKind {
    RoomContextMenu,
    MessageMenu,
    ReactionPicker,
    MentionMenu,
    AudienceMenu,
    EmojiPicker,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PopupPlacement {
    pub position: Point<Pixels>,
    pub anchor: Corner,
    pub max_width: Pixels,
    pub max_height: Pixels,
    pub placed_above: bool,
}

/// Computes viewport-aware, edge-clamped popup placement relative to a trigger box.
///
/// Opens above when `prefer_above` is true and space allows (flipping below when tight above);
/// opens below otherwise (flipping above when tight below). Always clamps horizontal origin and
/// constrains maximum width/height so popups never exit or clip past the window margins.
pub fn compute_popup_placement(
    trigger: Bounds<Pixels>,
    preferred_w: f32,
    preferred_h: f32,
    viewport: Size<Pixels>,
    prefer_above: bool,
    margin: f32,
) -> PopupPlacement {
    let vp_w = f32::from(viewport.width).max(320.0);
    let vp_h = f32::from(viewport.height).max(240.0);
    let max_w = (vp_w - margin * 2.0).min(preferred_w).max(160.0);

    let trig_top = f32::from(trigger.top()).clamp(margin, vp_h - margin);
    let trig_bottom = f32::from(trigger.bottom()).clamp(margin, vp_h - margin);
    let trig_left = f32::from(trigger.left());

    let space_above = (trig_top - margin - 6.0).max(0.0);
    let space_below = (vp_h - trig_bottom - margin - 6.0).max(0.0);
    let min_flip_threshold = preferred_h.min(180.0);

    let place_above = if prefer_above {
        space_above >= min_flip_threshold || space_above >= space_below
    } else {
        space_below < min_flip_threshold && space_above > space_below
    };

    let (anchor, pos_y, avail_h) = if place_above {
        (Corner::BottomLeft, (trig_top - 6.0).max(margin), space_above)
    } else {
        (Corner::TopLeft, (trig_bottom + 6.0).min(vp_h - margin), space_below)
    };

    let max_h = avail_h.min(preferred_h).max(100.0);
    let pos_x = trig_left
        .min(vp_w - margin - max_w)
        .max(margin);

    PopupPlacement {
        position: point(px(pos_x), px(pos_y)),
        anchor,
        max_width: px(max_w),
        max_height: px(max_h),
        placed_above: place_above,
    }
}

/// Computes boundary-clamped placement for pointer-origin menus (right-click, `•••`, reaction picker).
pub fn compute_point_menu_placement(
    anchor_pt: Point<Pixels>,
    preferred_w: f32,
    preferred_h: f32,
    viewport: Size<Pixels>,
    prefer_above: bool,
    margin: f32,
) -> PopupPlacement {
    let trig = Bounds {
        origin: point(anchor_pt.x, anchor_pt.y),
        size: Size {
            width: px(2.0),
            height: px(2.0),
        },
    };
    compute_popup_placement(trig, preferred_w, preferred_h, viewport, prefer_above, margin)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds_xywh(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(x), px(y)),
            size: Size {
                width: px(w),
                height: px(h),
            },
        }
    }

    #[test]
    fn mention_popup_opens_above_when_space_is_sufficient() {
        let vp = Size { width: px(1200.0), height: px(800.0) };
        let caret = bounds_xywh(340.0, 680.0, 2.0, 20.0);
        let p = compute_popup_placement(caret, 290.0, 240.0, vp, true, 8.0);
        assert!(p.placed_above);
        assert_eq!(p.anchor, Corner::BottomLeft);
        assert_eq!(p.position, point(px(340.0), px(674.0)));
        assert_eq!(p.max_height, px(240.0));
    }

    #[test]
    fn mention_popup_flips_below_when_above_space_is_too_small() {
        let vp = Size { width: px(1200.0), height: px(800.0) };
        let caret = bounds_xywh(340.0, 60.0, 2.0, 20.0);
        let p = compute_popup_placement(caret, 290.0, 240.0, vp, true, 8.0);
        assert!(!p.placed_above);
        assert_eq!(p.anchor, Corner::TopLeft);
        assert_eq!(p.position, point(px(340.0), px(86.0)));
    }

    #[test]
    fn popup_clamps_horizontal_right_edge_and_shrinks_width_on_narrow_viewport() {
        let vp = Size { width: px(360.0), height: px(600.0) };
        let trigger = bounds_xywh(300.0, 500.0, 20.0, 24.0);
        let p = compute_popup_placement(trigger, 290.0, 240.0, vp, true, 8.0);
        assert!(f32::from(p.position.x) + f32::from(p.max_width) <= 352.0);
        assert!(f32::from(p.position.x) >= 8.0);

        let tiny_vp = Size { width: px(320.0), height: px(400.0) };
        let p2 = compute_popup_placement(bounds_xywh(280.0, 300.0, 10.0, 20.0), 400.0, 260.0, tiny_vp, true, 8.0);
        assert!(f32::from(p2.max_width) <= 304.0);
        assert!(f32::from(p2.position.x) >= 8.0);
    }
}

