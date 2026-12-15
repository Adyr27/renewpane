use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse;
use iced::advanced::overlay;
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::Renderer as _;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::event::{self, Event};
use iced::widget::shader::Shader;
use iced::{window, Background, Border, Color, Element, Length, Rectangle, Size, Vector};

use crate::glass::pipeline::GlassCardProgram;
use crate::glass::uniforms::{GlassCardUniforms, GlassElevation};

/// Matches `shadow_pad = 3.0` for `elevation == 3` (`Pill`) in `glass_card.wgsl`.
pub const PILL_SHADOW_PAD: f32 = 3.0;
pub const CAPSULE_STIFFNESS: f32 = 340.0;
pub const CAPSULE_DAMPING: f32 = 27.5;
pub const CAPSULE_SUBSTEP_SEC: f32 = 1.0 / 240.0;

#[derive(Debug, Clone, Copy, Default)]
pub struct CapsuleSpring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
}

impl CapsuleSpring {
    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    pub fn is_settled(&self, eps_val: f32, eps_vel: f32) -> bool {
        (self.value - self.target).abs() < eps_val && self.velocity.abs() < eps_vel
    }

    /// Advances the spring using fixed `1/240s` substeps. Returns `true` while still moving.
    pub fn step_dt(&mut self, dt_sec: f32, eps_val: f32, eps_vel: f32) -> bool {
        if self.is_settled(eps_val, eps_vel) {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }

        let mut remaining = dt_sec.clamp(0.0, 0.05);
        while remaining > 0.0 {
            let dt = remaining.min(CAPSULE_SUBSTEP_SEC);
            let accel =
                -CAPSULE_STIFFNESS * (self.value - self.target) - CAPSULE_DAMPING * self.velocity;
            self.velocity += accel * dt;
            self.value += self.velocity * dt;
            remaining -= dt;
        }

        if self.is_settled(eps_val, eps_vel) {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CapsuleSprings {
    pub x: CapsuleSpring,
    pub y: CapsuleSpring,
    pub w: CapsuleSpring,
    pub h: CapsuleSpring,
    pub alpha: CapsuleSpring,
    pub press: CapsuleSpring,
    pub initialized: bool,
}

impl CapsuleSprings {
    pub fn set_targets(
        &mut self,
        rect: Option<Rectangle>,
        pressed: bool,
        reduced_motion: bool,
        has_active: bool,
    ) {
        let press_target = if pressed && rect.is_some() { 1.0 } else { 0.0 };

        if let Some(r) = rect {
            if !self.initialized {
                self.x.snap(r.x);
                self.y.snap(r.y);
                self.w.snap(r.width);
                self.h.snap(r.height);
                if has_active || reduced_motion {
                    self.alpha.snap(1.0);
                    self.press.snap(press_target);
                } else {
                    self.alpha.snap(0.0);
                    self.alpha.target = 1.0;
                    self.press.snap(0.0);
                    self.press.target = press_target;
                }
                self.initialized = true;
            } else if reduced_motion {
                self.x.snap(r.x);
                self.y.snap(r.y);
                self.w.snap(r.width);
                self.h.snap(r.height);
                self.alpha.snap(1.0);
                self.press.snap(press_target);
            } else if self.alpha.value <= 0.005 {
                self.x.snap(r.x);
                self.y.snap(r.y);
                self.w.snap(r.width);
                self.h.snap(r.height);
                self.alpha.target = 1.0;
                self.press.target = press_target;
            } else {
                self.x.target = r.x;
                self.y.target = r.y;
                self.w.target = r.width;
                self.h.target = r.height;
                self.alpha.target = 1.0;
                self.press.target = press_target;
            }
        } else {
            self.initialized = true;
            if reduced_motion {
                self.alpha.snap(0.0);
                self.press.snap(0.0);
            } else {
                self.alpha.target = 0.0;
                self.press.target = 0.0;
            }
        }
    }

    pub fn step(&mut self, dt_sec: f32, reduced_motion: bool) -> bool {
        if reduced_motion {
            self.x.snap(self.x.target);
            self.y.snap(self.y.target);
            self.w.snap(self.w.target);
            self.h.snap(self.h.target);
            self.alpha.snap(self.alpha.target);
            self.press.snap(self.press.target);
            return false;
        }

        let mx = self.x.step_dt(dt_sec, 0.02, 0.05);
        let my = self.y.step_dt(dt_sec, 0.02, 0.05);
        let mw = self.w.step_dt(dt_sec, 0.02, 0.05);
        let mh = self.h.step_dt(dt_sec, 0.02, 0.05);
        let ma = self.alpha.step_dt(dt_sec, 0.002, 0.005);
        let mp = self.press.step_dt(dt_sec, 0.002, 0.005);
        mx || my || mw || mh || ma || mp
    }

    pub fn is_moving(&self) -> bool {
        !self.x.is_settled(0.02, 0.05)
            || !self.y.is_settled(0.02, 0.05)
            || !self.w.is_settled(0.02, 0.05)
            || !self.h.is_settled(0.02, 0.05)
            || !self.alpha.is_settled(0.002, 0.005)
            || !self.press.is_settled(0.002, 0.005)
    }

    pub fn current_rect(&self) -> Rectangle {
        Rectangle {
            x: self.x.value,
            y: self.y.value,
            width: self.w.value.max(0.0),
            height: self.h.value.max(0.0),
        }
    }
}

#[derive(Debug, Default)]
struct CapsuleGroupState {
    springs: CapsuleSprings,
    hovered: Option<usize>,
    pressed: bool,
    last_redraw: Option<Instant>,
}

pub struct GlidingCapsuleGroup<'a, Message> {
    content: Element<'a, Message>,
    style: GlassCardUniforms,
    active: Option<usize>,
    follow_hover: bool,
    reduced_motion: bool,
    capsule_radius: Option<f32>,
}

impl<'a, Message> GlidingCapsuleGroup<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>, style: GlassCardUniforms) -> Self {
        Self {
            content: content.into(),
            style,
            active: None,
            follow_hover: true,
            reduced_motion: false,
            capsule_radius: None,
        }
    }

    pub fn active(mut self, active: Option<usize>) -> Self {
        self.active = active;
        self
    }

    #[allow(dead_code)]
    pub fn follow_hover(mut self, follow: bool) -> Self {
        self.follow_hover = follow;
        self
    }

    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    pub fn capsule_radius(mut self, radius: Option<f32>) -> Self {
        self.capsule_radius = radius;
        self
    }
}

pub fn gliding_item_button_style(
    text_col: Color,
    hover_text_col: Color,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    move |_, status| {
        let fg = match status {
            iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed => {
                hover_text_col
            }
            _ => text_col,
        };
        iced::widget::button::Style {
            background: None,
            text_color: fg,
            border: Border::default(),
            ..Default::default()
        }
    }
}

fn item_at(layout: Layout<'_>, cursor: mouse::Cursor) -> Option<usize> {
    let pos = cursor.position()?;
    let content_layout = layout.children().next()?;
    content_layout
        .children()
        .enumerate()
        .find(|(_, child)| child.bounds().contains(pos))
        .map(|(i, _)| i)
}

fn item_rect(layout: Layout<'_>, idx: usize) -> Option<Rectangle> {
    let group_pos = layout.bounds().position();
    let content_layout = layout.children().next()?;
    let child = content_layout.children().nth(idx)?;
    let b = child.bounds();
    Some(Rectangle {
        x: b.x - group_pos.x - PILL_SHADOW_PAD,
        y: b.y - group_pos.y - PILL_SHADOW_PAD,
        width: b.width + 2.0 * PILL_SHADOW_PAD,
        height: b.height + 2.0 * PILL_SHADOW_PAD,
    })
}

fn squashed_bounds(group_bounds: Rectangle, capsule_rect: Rectangle, press: f32) -> Rectangle {
    let squash = press.clamp(0.0, 1.0) * 1.5;
    Rectangle {
        x: group_bounds.x + capsule_rect.x + squash,
        y: group_bounds.y + capsule_rect.y + squash,
        width: (capsule_rect.width - 2.0 * squash).max(2.0),
        height: (capsule_rect.height - 2.0 * squash).max(2.0),
    }
}

impl<'a, Message: 'a> Widget<Message, iced::Theme, iced::Renderer>
    for GlidingCapsuleGroup<'a, Message>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<CapsuleGroupState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(CapsuleGroupState::default())
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let content_node = self
            .content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits);
        let size = content_node.size();
        layout::Node::with_children(size, vec![content_node])
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let group_bounds = layout.bounds();
        let state = tree.state.downcast_ref::<CapsuleGroupState>();

        let (capsule_rect, alpha, press) = if state.springs.initialized {
            (
                state.springs.current_rect(),
                state.springs.alpha.value.clamp(0.0, 1.0),
                state.springs.press.value.clamp(0.0, 1.0),
            )
        } else if let Some(idx) = self.active {
            if let Some(r) = item_rect(layout, idx) {
                (r, 1.0, 0.0)
            } else {
                (Rectangle::default(), 0.0, 0.0)
            }
        } else {
            (Rectangle::default(), 0.0, 0.0)
        };

        if alpha > 0.005 && capsule_rect.width > 2.0 && capsule_rect.height > 2.0 {
            let draw_bounds = squashed_bounds(group_bounds, capsule_rect, press);
            let corner_radius = self
                .capsule_radius
                .unwrap_or(((draw_bounds.height - 2.0 * PILL_SHADOW_PAD).max(2.0)) * 0.5);

            if self.style.quality_tier == 3 {
                let mut r = self.style.tint_rgb[0];
                let mut g = self.style.tint_rgb[1];
                let mut b = self.style.tint_rgb[2];
                if self.style.accent_mode != 0 && self.style.accent_strength > 0.01 {
                    let mix = (self.style.accent_strength * 0.35).clamp(0.0, 0.45);
                    r = r * (1.0 - mix) + self.style.accent_rgb[0] * mix;
                    g = g * (1.0 - mix) + self.style.accent_rgb[1] * mix;
                    b = b * (1.0 - mix) + self.style.accent_rgb[2] * mix;
                }
                let bg_bounds = Rectangle {
                    x: draw_bounds.x + PILL_SHADOW_PAD,
                    y: draw_bounds.y + PILL_SHADOW_PAD,
                    width: (draw_bounds.width - 2.0 * PILL_SHADOW_PAD).max(2.0),
                    height: (draw_bounds.height - 2.0 * PILL_SHADOW_PAD).max(2.0),
                };
                renderer.fill_quad(
                    Quad {
                        bounds: bg_bounds,
                        border: Border {
                            color: Color::from_rgba(
                                self.style.rim_rgb[0],
                                self.style.rim_rgb[1],
                                self.style.rim_rgb[2],
                                0.35 * alpha,
                            ),
                            width: 1.0,
                            radius: corner_radius.into(),
                        },
                        ..Default::default()
                    },
                    Background::Color(Color::from_rgba(r, g, b, 0.85 * alpha)),
                );
            } else {
                let mut u = self.style;
                u.elevation = GlassElevation::Pill.as_u32();
                u.opacity = alpha;
                u.press = press;
                u.hover = if state.hovered.is_some() { 1.0 } else { 0.0 };
                u.corner_radius = corner_radius;

                let sh = Shader::new(GlassCardProgram { uniforms: u });
                let sh_tree = Tree::new(&sh as &dyn Widget<Message, iced::Theme, iced::Renderer>);
                let sh_node = layout::Node::new(draw_bounds.size())
                    .translate(Vector::new(draw_bounds.x, draw_bounds.y));
                Widget::draw(
                    &sh,
                    &sh_tree,
                    renderer,
                    theme,
                    style,
                    Layout::new(&sh_node),
                    cursor,
                    viewport,
                );
            }
        }

        if let Some(content_layout) = layout.children().next() {
            renderer.with_layer(group_bounds, |r| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    r,
                    theme,
                    style,
                    content_layout,
                    cursor,
                    viewport,
                );
            });
        }
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(content_layout) = layout.children().next() {
            self.content.as_widget().operate(
                &mut tree.children[0],
                content_layout,
                renderer,
                operation,
            );
        }
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        let mut status = event::Status::Ignored;
        if let Some(content_layout) = layout.children().next() {
            status = self.content.as_widget_mut().on_event(
                &mut tree.children[0],
                event.clone(),
                content_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }

        let state = tree.state.downcast_mut::<CapsuleGroupState>();
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let new_hovered = item_at(layout, cursor);
                if new_hovered != state.hovered {
                    state.hovered = new_hovered;
                    let target_idx = if self.follow_hover {
                        state.hovered.or(self.active)
                    } else {
                        self.active
                    };
                    let rect = target_idx.and_then(|idx| item_rect(layout, idx));
                    state.springs.set_targets(
                        rect,
                        state.pressed,
                        self.reduced_motion,
                        self.active.is_some(),
                    );
                    if state.springs.is_moving() || self.reduced_motion {
                        shell.request_redraw(window::RedrawRequest::NextFrame);
                    }
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if state.hovered.is_some() || state.pressed {
                    state.hovered = None;
                    state.pressed = false;
                    let target_idx = self.active;
                    let rect = target_idx.and_then(|idx| item_rect(layout, idx));
                    state.springs.set_targets(
                        rect,
                        false,
                        self.reduced_motion,
                        self.active.is_some(),
                    );
                    if state.springs.is_moving() || self.reduced_motion {
                        shell.request_redraw(window::RedrawRequest::NextFrame);
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let hit = item_at(layout, cursor);
                if hit.is_some() {
                    state.hovered = hit;
                    state.pressed = true;
                    let target_idx = if self.follow_hover {
                        state.hovered.or(self.active)
                    } else {
                        self.active
                    };
                    let rect = target_idx.and_then(|idx| item_rect(layout, idx));
                    state.springs.set_targets(
                        rect,
                        true,
                        self.reduced_motion,
                        self.active.is_some(),
                    );
                    shell.request_redraw(window::RedrawRequest::NextFrame);
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.pressed {
                    state.pressed = false;
                    let target_idx = if self.follow_hover {
                        state.hovered.or(self.active)
                    } else {
                        self.active
                    };
                    let rect = target_idx.and_then(|idx| item_rect(layout, idx));
                    state.springs.set_targets(
                        rect,
                        false,
                        self.reduced_motion,
                        self.active.is_some(),
                    );
                    shell.request_redraw(window::RedrawRequest::NextFrame);
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                let target_idx = if self.follow_hover {
                    state.hovered.or(self.active)
                } else {
                    self.active
                };
                let rect = target_idx.and_then(|idx| item_rect(layout, idx));
                state.springs.set_targets(
                    rect,
                    state.pressed,
                    self.reduced_motion,
                    self.active.is_some(),
                );
                let dt = state.last_redraw.map_or(1.0 / 60.0, |prev| {
                    now.saturating_duration_since(prev)
                        .as_secs_f32()
                        .clamp(0.0001, 0.05)
                });
                state.last_redraw = Some(now);
                let moving = state.springs.step(dt, self.reduced_motion);
                if moving {
                    shell.request_redraw(window::RedrawRequest::NextFrame);
                } else {
                    state.last_redraw = None;
                }
            }
            _ => {}
        }

        status
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if let Some(content_layout) = layout.children().next() {
            self.content.as_widget().mouse_interaction(
                &tree.children[0],
                content_layout,
                cursor,
                viewport,
                renderer,
            )
        } else {
            mouse::Interaction::default()
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        layout.children().next().and_then(|content_layout| {
            self.content.as_widget_mut().overlay(
                &mut tree.children[0],
                content_layout,
                renderer,
                translation,
            )
        })
    }
}

impl<'a, Message: 'a> From<GlidingCapsuleGroup<'a, Message>> for Element<'a, Message> {
    fn from(group: GlidingCapsuleGroup<'a, Message>) -> Self {
        Self::new(group)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_springs_converge_and_settle_to_idle() {
        let mut springs = CapsuleSprings::default();
        let r1 = Rectangle::new(iced::Point::new(10.0, 4.0), Size::new(90.0, 36.0));
        let r2 = Rectangle::new(iced::Point::new(112.0, 4.0), Size::new(124.0, 40.0));

        springs.set_targets(Some(r1), false, false, true);
        assert!(springs.initialized);
        assert!(!springs.is_moving());
        assert_eq!(springs.alpha.value, 1.0);

        springs.set_targets(Some(r2), false, false, true);
        assert!(springs.is_moving());

        let mut steps = 0;
        let mut still_moving = true;
        while still_moving && steps < 120 {
            still_moving = springs.step(1.0 / 60.0, false);
            steps += 1;
        }
        assert!(!still_moving, "springs should settle within 2s");
        assert!(!springs.is_moving());
        assert!((springs.x.value - r2.x).abs() < 0.05);
        assert!((springs.y.value - r2.y).abs() < 0.05);
        assert!((springs.w.value - r2.width).abs() < 0.05);
        assert!((springs.h.value - r2.height).abs() < 0.05);
        assert!((springs.alpha.value - 1.0).abs() < 0.005);
    }

    #[test]
    fn press_squash_drives_press_spring_and_insets_bounds() {
        let mut springs = CapsuleSprings::default();
        let r = Rectangle::new(iced::Point::new(0.0, 0.0), Size::new(100.0, 40.0));
        springs.set_targets(Some(r), false, false, true);
        assert_eq!(springs.press.value, 0.0);

        springs.set_targets(Some(r), true, false, true);
        for _ in 0..30 {
            springs.step(1.0 / 60.0, false);
        }
        assert!(springs.press.value > 0.7);
        let squashed = squashed_bounds(
            Rectangle::new(iced::Point::new(50.0, 20.0), Size::new(200.0, 40.0)),
            springs.current_rect(),
            springs.press.value,
        );
        assert!(squashed.width < r.width);
        assert!(squashed.height < r.height);
        assert!(squashed.x > 50.0);

        springs.set_targets(Some(r), false, false, true);
        let mut settled = false;
        for _ in 0..90 {
            if !springs.step(1.0 / 60.0, false) {
                settled = true;
                break;
            }
        }
        assert!(settled);
        assert_eq!(springs.press.value, 0.0);
    }

    #[test]
    fn reduced_motion_snaps_immediately_and_reports_idle() {
        let mut springs = CapsuleSprings::default();
        let r1 = Rectangle::new(iced::Point::new(0.0, 0.0), Size::new(80.0, 32.0));
        let r2 = Rectangle::new(iced::Point::new(160.0, 12.0), Size::new(140.0, 44.0));

        springs.set_targets(Some(r1), false, true, true);
        springs.set_targets(Some(r2), true, true, true);

        assert!(!springs.is_moving());
        assert!(!springs.step(1.0 / 60.0, true));
        assert_eq!(springs.x.value, r2.x);
        assert_eq!(springs.y.value, r2.y);
        assert_eq!(springs.w.value, r2.width);
        assert_eq!(springs.h.value, r2.height);
        assert_eq!(springs.alpha.value, 1.0);
        assert_eq!(springs.press.value, 1.0);
    }
}
