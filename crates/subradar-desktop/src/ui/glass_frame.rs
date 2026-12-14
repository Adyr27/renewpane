use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse;
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::{self, Operation, Tree};
use iced::advanced::Renderer as _;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::event::{self, Event};
use iced::{Element, Length, Rectangle, Size, Vector};

/// A layout-preserving glass frame that sizes to its content (or explicit
/// width/height/max_height constraints) and renders a WGSL shader layer
/// strictly behind the content at the exact resolved bounds.
pub struct GlassFrame<'a, Message> {
    shader: Option<Element<'a, Message>>,
    content: Element<'a, Message>,
    width: Length,
    height: Length,
    max_height: f32,
}

impl<'a, Message> GlassFrame<'a, Message> {
    pub fn new(
        shader: Option<impl Into<Element<'a, Message>>>,
        content: impl Into<Element<'a, Message>>,
    ) -> Self {
        let content = content.into();
        let size_hint = content.as_widget().size_hint();
        Self {
            shader: shader.map(Into::into),
            content,
            width: size_hint.width,
            height: size_hint.height,
            max_height: f32::INFINITY,
        }
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    pub fn max_height(mut self, max_height: f32) -> Self {
        self.max_height = max_height;
        self
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for GlassFrame<'a, Message> {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn children(&self) -> Vec<Tree> {
        match &self.shader {
            Some(sh) => vec![Tree::new(sh), Tree::new(&self.content)],
            None => vec![Tree::new(&self.content)],
        }
    }

    fn diff(&self, tree: &mut Tree) {
        match &self.shader {
            Some(sh) => tree.diff_children(&[sh, &self.content]),
            None => tree.diff_children(&[&self.content]),
        }
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let limits = limits
            .width(self.width)
            .height(self.height)
            .max_height(self.max_height);

        let content_idx = usize::from(self.shader.is_some());
        let content_node =
            self.content
                .as_widget()
                .layout(&mut tree.children[content_idx], renderer, &limits);
        let size = limits.resolve(self.width, self.height, content_node.size());

        if let Some(sh) = &self.shader {
            let shader_limits = layout::Limits::new(size, size);
            let shader_node =
                sh.as_widget()
                    .layout(&mut tree.children[0], renderer, &shader_limits);
            layout::Node::with_children(size, vec![shader_node, content_node])
        } else {
            layout::Node::with_children(size, vec![content_node])
        }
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
        let mut children = layout.children();
        if let Some(sh) = &self.shader {
            if let Some(sh_layout) = children.next() {
                sh.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    sh_layout,
                    cursor,
                    viewport,
                );
            }
            if let Some(content_layout) = children.next() {
                renderer.with_layer(content_layout.bounds(), |renderer| {
                    self.content.as_widget().draw(
                        &tree.children[1],
                        renderer,
                        theme,
                        style,
                        content_layout,
                        cursor,
                        viewport,
                    );
                });
            }
        } else if let Some(content_layout) = children.next() {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                content_layout,
                cursor,
                viewport,
            );
        }
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let idx = usize::from(self.shader.is_some());
        if let Some(content_layout) = layout.children().nth(idx) {
            self.content.as_widget().operate(
                &mut tree.children[idx],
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
        let idx = usize::from(self.shader.is_some());
        if let Some(content_layout) = layout.children().nth(idx) {
            self.content.as_widget_mut().on_event(
                &mut tree.children[idx],
                event,
                content_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            )
        } else {
            event::Status::Ignored
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let idx = usize::from(self.shader.is_some());
        if let Some(content_layout) = layout.children().nth(idx) {
            self.content.as_widget().mouse_interaction(
                &tree.children[idx],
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
        let idx = usize::from(self.shader.is_some());
        layout.children().nth(idx).and_then(|content_layout| {
            self.content.as_widget_mut().overlay(
                &mut tree.children[idx],
                content_layout,
                renderer,
                translation,
            )
        })
    }
}

impl<'a, Message: 'a> From<GlassFrame<'a, Message>> for Element<'a, Message> {
    fn from(frame: GlassFrame<'a, Message>) -> Self {
        Self::new(frame)
    }
}

#[allow(dead_code)]
fn _assert_widget_tree_import(_: widget::Id) {}
