//! Shared responsive layout metrics for VELEHO 3.0.
//!
//! All board zones, opponent seats, hand fan dimensions, FX anchor points,
//! toast lanes, banners, and modal sizes derive from [`LayoutMetrics`], which
//! is recomputed whenever the window size changes.

use bevy::prelude::*;

/// Aspect ratio of the background parchment image (`board_bg.png`, 1600×1000).
pub const BOARD_BG_W: f32 = 1600.0;
pub const BOARD_BG_H: f32 = 1000.0;

/// Maximum logical content width so ultrawide monitors keep controls grouped
/// while the background remains full-bleed.
pub const MAX_CONTENT_W: f32 = 1680.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutTier {
    /// Tablets, laptops, and desktops (`win_w >= win_h`, `win_h >= 560`, `win_w >= 960`).
    Standard,
    /// Mobile screens in landscape and compact short/narrow landscape windows.
    Compact,
    /// Portrait phones/tablets (`win_w < win_h`).
    Portrait,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastLayout {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub gap: f32,
    pub max_visible: usize,
}

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct LayoutMetrics {
    pub win_w: f32,
    pub win_h: f32,
    pub ui_scale: f32,
    pub tier: LayoutTier,
    pub board_w: f32,
    pub board_h: f32,
    pub content_w: f32,
    pub content_left: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub section_gap: f32,
    pub top_bar_h: f32,
    pub opp_row_h: f32,
    pub opp_gap: f32,
    pub opp_w: f32,
    pub arena_top: f32,
    pub arena_h: f32,
    pub dock_h: f32,
    pub dock_gap: f32,
    pub human_w: f32,
    pub hand_w: f32,
    pub action_w: f32,
    pub hand_card_w: f32,
    pub hand_card_h: f32,
}

impl Default for LayoutMetrics {
    fn default() -> Self {
        Self::from_window(1440.0, 900.0)
    }
}

impl LayoutMetrics {
    pub fn from_window(raw_w: f32, raw_h: f32) -> Self {
        let win_w = raw_w.max(320.0);
        let win_h = raw_h.max(240.0);

        let (tier, ui_scale) = if win_w < win_h {
            let s = (win_w / 620.0).min(win_h / 860.0).clamp(0.35, 3.0);
            (LayoutTier::Portrait, s)
        } else if win_h < 560.0 || win_w < 960.0 {
            let s = (win_h / 540.0).min(win_w / 920.0).clamp(0.30, 3.0);
            (LayoutTier::Compact, s)
        } else {
            let s = (win_h / 820.0).min(win_w / 1120.0).clamp(0.45, 4.0);
            (LayoutTier::Standard, s)
        };

        let board_w = win_w / ui_scale;
        let board_h = win_h / ui_scale;
        let content_w = board_w.min(MAX_CONTENT_W);
        let content_left = (board_w - content_w) * 0.5;

        let (
            pad_x,
            pad_y,
            section_gap,
            top_bar_h,
            opp_row_h,
            opp_gap,
            dock_h,
            dock_gap,
            human_w,
            hand_w,
            action_w,
            hand_card_h,
        ) = match tier {
            LayoutTier::Compact => {
                let pad_x = 10.0;
                let pad_y = 6.0;
                let section_gap = 6.0;
                let top_bar_h = 42.0;
                let opp_row_h = 106.0;
                let opp_gap = 8.0;
                let dock_h = 236.0;
                let dock_gap = 8.0;
                let human_w = if content_w < 1020.0 { 164.0 } else { 184.0 };
                let action_w = (content_w * 0.29).clamp(284.0, 336.0);
                let hand_w = (content_w - pad_x * 2.0 - human_w - action_w - dock_gap * 2.0).max(320.0);
                let hand_card_h = 180.0;
                (
                    pad_x,
                    pad_y,
                    section_gap,
                    top_bar_h,
                    opp_row_h,
                    opp_gap,
                    dock_h,
                    dock_gap,
                    human_w,
                    hand_w,
                    action_w,
                    hand_card_h,
                )
            }
            LayoutTier::Standard => {
                let pad_x = 18.0;
                let pad_y = 12.0;
                let section_gap = 12.0;
                let top_bar_h = 50.0;
                let opp_row_h = 122.0;
                let opp_gap = 14.0;
                let dock_h = 260.0;
                let dock_gap = 12.0;
                let human_w = 236.0;
                let action_w = (content_w * 0.28).clamp(350.0, 416.0);
                let hand_w = (content_w - pad_x * 2.0 - human_w - action_w - dock_gap * 2.0).max(360.0);
                let hand_card_h = 204.0;
                (
                    pad_x,
                    pad_y,
                    section_gap,
                    top_bar_h,
                    opp_row_h,
                    opp_gap,
                    dock_h,
                    dock_gap,
                    human_w,
                    hand_w,
                    action_w,
                    hand_card_h,
                )
            }
            LayoutTier::Portrait => {
                let pad_x = 10.0;
                let pad_y = 8.0;
                let section_gap = 8.0;
                let top_bar_h = 68.0;
                let opp_row_h = 114.0;
                let opp_gap = 6.0;
                let dock_gap = 6.0;
                let fixed_above_arena = pad_y + top_bar_h + section_gap + opp_row_h + section_gap;
                let max_dock_h = (board_h - fixed_above_arena - 120.0 - section_gap - pad_y).max(360.0);
                let dock_h = 496.0_f32.min(max_dock_h);
                let inner_w = (content_w - pad_x * 2.0).max(320.0);
                let hand_card_h = if dock_h < 460.0 { 142.0 } else { 162.0 };
                (
                    pad_x,
                    pad_y,
                    section_gap,
                    top_bar_h,
                    opp_row_h,
                    opp_gap,
                    dock_h,
                    dock_gap,
                    inner_w,
                    inner_w,
                    inner_w,
                    hand_card_h,
                )
            }
        };

        let hand_card_w = hand_card_h / 1.4;
        let opp_w = ((content_w - pad_x * 2.0 - opp_gap * 2.0) / 3.0).max(160.0);
        let arena_top = pad_y + top_bar_h + section_gap + opp_row_h + section_gap;
        let arena_h = (board_h - arena_top - dock_h - section_gap - pad_y).max(116.0);

        Self {
            win_w,
            win_h,
            ui_scale,
            tier,
            board_w,
            board_h,
            content_w,
            content_left,
            pad_x,
            pad_y,
            section_gap,
            top_bar_h,
            opp_row_h,
            opp_gap,
            opp_w,
            arena_top,
            arena_h,
            dock_h,
            dock_gap,
            human_w,
            hand_w,
            action_w,
            hand_card_w,
            hand_card_h,
        }
    }

    pub fn is_compact(&self) -> bool {
        self.tier == LayoutTier::Compact
    }

    pub fn is_portrait(&self) -> bool {
        self.tier == LayoutTier::Portrait
    }

    pub fn hand_fan_w(&self) -> f32 {
        (self.hand_w - 20.0).max(200.0)
    }

    /// Portrait-mode stacked dock sub-heights: `(human_h, hand_h, action_h)`.
    pub fn portrait_dock_heights(&self) -> (f32, f32, f32) {
        let avail = (self.dock_h - self.dock_gap * 2.0).max(300.0);
        let human_h = 60.0_f32.min(avail * 0.14).max(50.0);
        let hand_h = (self.hand_card_h + 42.0).min(avail * 0.44);
        let action_h = (avail - human_h - hand_h).max(140.0);
        (human_h, hand_h, action_h)
    }

    /// Scale factor for FX cards/projectiles relative to standard desktop art.
    pub fn fx_scale(&self) -> f32 {
        match self.tier {
            LayoutTier::Standard => 1.0,
            LayoutTier::Compact => 0.78,
            LayoutTier::Portrait => 0.74,
        }
    }

    /// Aspect-preserving cover rectangle `(left, top, width, height)` for the
    /// `1600×1000` background parchment so the board fills the entire viewport
    /// with no black bars and no distortion.
    pub fn board_bg_cover(&self) -> (f32, f32, f32, f32) {
        let sx = self.board_w / BOARD_BG_W;
        let sy = self.board_h / BOARD_BG_H;
        let s = sx.max(sy);
        let w = BOARD_BG_W * s;
        let h = BOARD_BG_H * s;
        ((self.board_w - w) * 0.5, (self.board_h - h) * 0.5, w, h)
    }

    /// Anchor point (in virtual board coordinates) for each wizard's seat.
    pub fn wizard_anchor(&self, pid: usize) -> Vec2 {
        match pid {
            0 => {
                let dock_top = self.board_h - self.pad_y - self.dock_h;
                match self.tier {
                    LayoutTier::Portrait => {
                        let (human_h, _, _) = self.portrait_dock_heights();
                        Vec2::new(self.content_left + self.pad_x + 44.0, dock_top + human_h * 0.5)
                    }
                    _ => Vec2::new(
                        self.content_left + self.pad_x + self.human_w * 0.5,
                        dock_top + self.dock_h * 0.5,
                    ),
                }
            }
            1 | 2 | 3 => {
                let i = (pid - 1) as f32;
                let x = self.content_left + self.pad_x + i * (self.opp_w + self.opp_gap) + self.opp_w * 0.5;
                let y = self.pad_y + self.top_bar_h + self.section_gap + self.opp_row_h * 0.5;
                Vec2::new(x, y)
            }
            _ => Vec2::new(self.board_w * 0.5, self.arena_top + self.arena_h * 0.5),
        }
    }

    /// Centre of each wizard's hand, where a played card's spell launches from.
    pub fn cast_origin(&self, pid: usize) -> Vec2 {
        if pid == 0 {
            let dock_top = self.board_h - self.pad_y - self.dock_h;
            match self.tier {
                LayoutTier::Portrait => {
                    let (human_h, hand_h, _) = self.portrait_dock_heights();
                    Vec2::new(
                        self.content_left + self.content_w * 0.5,
                        dock_top + human_h + self.dock_gap + hand_h * 0.55,
                    )
                }
                _ => {
                    let hand_left = self.content_left + self.pad_x + self.human_w + self.dock_gap;
                    Vec2::new(hand_left + self.hand_w * 0.5, dock_top + self.dock_h * 0.52)
                }
            }
        } else {
            let a = self.wizard_anchor(pid);
            Vec2::new(a.x + self.opp_w * 0.22, a.y + 4.0)
        }
    }

    /// Top-left corner of a flying played card.
    pub fn card_origin(&self, pid: usize) -> Vec2 {
        let c = self.cast_origin(pid);
        let s = self.fx_scale();
        Vec2::new(c.x - 46.0 * s, c.y - 64.0 * s)
    }

    /// Center width of the playable arena cluster (excluding the reserved toast lane).
    pub fn arena_cluster_rect(&self) -> (f32, f32, f32, f32) {
        let inner_left = self.content_left + self.pad_x;
        let inner_w = (self.content_w - self.pad_x * 2.0).max(240.0);
        if self.tier == LayoutTier::Portrait {
            (inner_left, self.arena_top, inner_w, self.arena_h)
        } else {
            let toast_w = self.toast_layout().width;
            let gap = if self.is_compact() { 8.0 } else { 14.0 };
            let cluster_w = (inner_w - toast_w - gap).max(280.0);
            (inner_left, self.arena_top, cluster_w, self.arena_h)
        }
    }

    /// Top-left-ish target position for cards flying into the discard pile.
    pub fn discard_pos(&self) -> Vec2 {
        let (left, top, width, height) = self.arena_cluster_rect();
        let center_y = top + height * 0.5;
        let s = self.fx_scale();
        let pile_offset_x = (width * 0.28).min(240.0);
        Vec2::new(left + width * 0.5 + pile_offset_x - 46.0 * s, center_y - 64.0 * s)
    }

    /// Toast feed placement inside the reserved right lane (landscape) or
    /// centered near the top of the middle arena (portrait).
    pub fn toast_layout(&self) -> ToastLayout {
        match self.tier {
            LayoutTier::Standard => {
                let width = (self.content_w * 0.28).clamp(320.0, 416.0);
                let left = self.content_left + self.content_w - self.pad_x - width;
                let height = 98.0;
                let gap = 8.0;
                let max_visible = (((self.arena_h + gap) / (height + gap)).floor() as usize).clamp(1, 3);
                let total_h = max_visible as f32 * height + (max_visible.saturating_sub(1)) as f32 * gap;
                let top = self.arena_top + (self.arena_h - total_h).max(0.0) * 0.5;
                ToastLayout {
                    left,
                    top,
                    width,
                    height,
                    gap,
                    max_visible,
                }
            }
            LayoutTier::Compact => {
                let width = (self.content_w * 0.29).clamp(270.0, 336.0);
                let left = self.content_left + self.content_w - self.pad_x - width;
                let height = if self.arena_h >= 166.0 { 72.0 } else { 86.0 };
                let gap = 6.0;
                let max_visible = (((self.arena_h + gap) / (height + gap)).floor() as usize).clamp(1, 2);
                let total_h = max_visible as f32 * height + (max_visible.saturating_sub(1)) as f32 * gap;
                let top = self.arena_top + (self.arena_h - total_h).max(0.0) * 0.5;
                ToastLayout {
                    left,
                    top,
                    width,
                    height,
                    gap,
                    max_visible,
                }
            }
            LayoutTier::Portrait => {
                let width = (self.content_w - self.pad_x * 2.0).clamp(280.0, 560.0);
                let left = (self.board_w - width) * 0.5;
                let height = 74.0;
                let top = self.arena_top + 4.0;
                ToastLayout {
                    left,
                    top,
                    width,
                    height,
                    gap: 6.0,
                    max_visible: 1,
                }
            }
        }
    }

    /// `(left, top, width)` for top-centered presentation banners.
    pub fn banner_rect(&self) -> (f32, f32, f32) {
        let max_w = (self.board_w - 24.0).max(260.0);
        let width = match self.tier {
            LayoutTier::Standard => 680.0_f32.min(max_w),
            LayoutTier::Compact => 520.0_f32.min(max_w),
            LayoutTier::Portrait => 560.0_f32.min(max_w),
        };
        let top = if self.is_compact() { 4.0 } else { 10.0 };
        ((self.board_w - width) * 0.5, top, width)
    }

    /// Clamp an ideal modal size inside the current virtual viewport.
    pub fn modal_size(&self, ideal_w: f32, ideal_h: f32) -> (f32, f32) {
        let max_w = (self.board_w - 24.0).max(260.0);
        let max_h = (self.board_h - 20.0).max(200.0);
        (ideal_w.min(max_w), ideal_h.min(max_h))
    }

    /// True if `other` differs enough to warrant updating `UiScale` and rebuilding UI.
    pub fn needs_rebuild(&self, other: &LayoutMetrics) -> bool {
        self.tier != other.tier
            || (self.ui_scale - other.ui_scale).abs() > 0.002
            || (self.board_w - other.board_w).abs() > 1.0
            || (self.board_h - other.board_h).abs() > 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORTS: &[(f32, f32, LayoutTier)] = &[
        (667.0, 375.0, LayoutTier::Compact),
        (844.0, 390.0, LayoutTier::Compact),
        (915.0, 412.0, LayoutTier::Compact),
        (640.0, 360.0, LayoutTier::Compact),
        (1024.0, 768.0, LayoutTier::Standard),
        (1280.0, 720.0, LayoutTier::Standard),
        (1440.0, 900.0, LayoutTier::Standard),
        (1920.0, 1080.0, LayoutTier::Standard),
        (2560.0, 1080.0, LayoutTier::Standard),
        (390.0, 844.0, LayoutTier::Portrait),
    ];

    #[test]
    fn all_target_viewports_fill_screen_with_healthy_zones() {
        for &(w, h, expected_tier) in VIEWPORTS {
            let m = LayoutMetrics::from_window(w, h);
            assert_eq!(m.tier, expected_tier, "viewport {w}x{h} tier mismatch");
            assert!(
                (m.board_w * m.ui_scale - w).abs() < 0.1,
                "viewport {w}x{h} must fill width"
            );
            assert!(
                (m.board_h * m.ui_scale - h).abs() < 0.1,
                "viewport {w}x{h} must fill height"
            );
            assert!(m.arena_h >= 116.0, "viewport {w}x{h} arena collapsed: {}", m.arena_h);
            assert!(m.hand_w >= 300.0, "viewport {w}x{h} hand too narrow: {}", m.hand_w);
            assert!(m.opp_w >= 160.0, "viewport {w}x{h} opp too narrow: {}", m.opp_w);
            assert!(m.hand_fan_w() >= 200.0, "viewport {w}x{h} fan too narrow");

            // Background cover must span the whole viewport without gaps.
            let (bl, bt, bw, bh) = m.board_bg_cover();
            assert!(bl <= 0.01 && bt <= 0.01, "bg left/top gap on {w}x{h}");
            assert!(bl + bw >= m.board_w - 0.1, "bg right gap on {w}x{h}");
            assert!(bt + bh >= m.board_h - 0.1, "bg bottom gap on {w}x{h}");
            assert!(
                ((bw / bh) - (BOARD_BG_W / BOARD_BG_H)).abs() < 0.001,
                "bg aspect distorted on {w}x{h}"
            );

            // Anchors must lie strictly inside virtual viewport.
            for pid in 0..4 {
                let a = m.wizard_anchor(pid);
                assert!(
                    a.x >= 0.0 && a.x <= m.board_w && a.y >= 0.0 && a.y <= m.board_h,
                    "anchor {pid} out of bounds on {w}x{h}: {a}"
                );
                let c = m.cast_origin(pid);
                assert!(
                    c.x >= 0.0 && c.x <= m.board_w && c.y >= 0.0 && c.y <= m.board_h,
                    "cast origin {pid} out of bounds on {w}x{h}: {c}"
                );
            }

            // Toast lane & banner must fit inside viewport.
            let t = m.toast_layout();
            assert!(t.left >= 0.0 && t.left + t.width <= m.board_w + 0.1, "toast X OOB on {w}x{h}");
            assert!(t.top >= 0.0 && t.top + t.height <= m.board_h + 0.1, "toast Y OOB on {w}x{h}");
            let (bx, by, bw_b) = m.banner_rect();
            assert!(bx >= 0.0 && bx + bw_b <= m.board_w + 0.1 && by >= 0.0, "banner OOB on {w}x{h}");

            // Modals must clamp within viewport margins.
            let (mw, mh) = m.modal_size(1320.0, 884.0);
            assert!(mw <= m.board_w - 23.9 && mh <= m.board_h - 19.9, "modal OOB on {w}x{h}");
        }
    }

    #[test]
    fn ultrawide_caps_content_width_and_centers() {
        let m = LayoutMetrics::from_window(2560.0, 1080.0);
        assert!(m.content_w <= MAX_CONTENT_W + 0.01);
        assert!(m.content_left > 0.0);
        assert!(((m.board_w - m.content_w) * 0.5 - m.content_left).abs() < 0.01);
    }

    #[test]
    fn landscape_toast_lane_does_not_overlap_arena_cluster() {
        for &(w, h, tier) in VIEWPORTS {
            if tier == LayoutTier::Portrait {
                continue;
            }
            let m = LayoutMetrics::from_window(w, h);
            let (cx, _, cw, _) = m.arena_cluster_rect();
            let t = m.toast_layout();
            assert!(
                cx + cw <= t.left + 0.1,
                "cluster overlaps toast lane on {w}x{h}: {} > {}",
                cx + cw,
                t.left
            );
        }
    }
}
