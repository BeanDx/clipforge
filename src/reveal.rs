// Expands and collapses content by height, like a CSS grid-template-rows 0fr → 1fr transition:
// the block takes p of its full height, the rest is clipped, and the content slides down a little as it opens
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::{Element, Event, Length, Rectangle, Size, Vector};

pub struct Reveal<'a, M, T, R> {
    content: Element<'a, M, T, R>,
    p: f32,
}

pub fn reveal<'a, M, T, R>(content: impl Into<Element<'a, M, T, R>>, p: f32) -> Reveal<'a, M, T, R> {
    Reveal { content: content.into(), p: p.clamp(0.0, 1.0) }
}

impl<'a, M, T, R: renderer::Renderer> Widget<M, T, R> for Reveal<'a, M, T, R> {
    fn size(&self) -> Size<Length> {
        Size::new(self.content.as_widget().size().width, Length::Shrink)
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &R, limits: &layout::Limits) -> layout::Node {
        let child = self.content.as_widget_mut().layout(&mut tree.children[0], renderer, &limits.loose());
        let s = child.size();
        layout::Node::with_children(Size::new(s.width, s.height * self.p), vec![child])
    }
    fn draw(&self, tree: &Tree, renderer: &mut R, theme: &T, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        if self.p <= 0.0 {
            return;
        }
        let child = layout.children().next().unwrap();
        if self.p >= 1.0 {
            self.content.as_widget().draw(&tree.children[0], renderer, theme, style, child, cursor, viewport);
            return;
        }
        let off = Vector::new(0.0, -(1.0 - self.p) * 10.0);
        renderer.with_layer(layout.bounds(), |r| {
            r.with_translation(off, |r| self.content.as_widget().draw(&tree.children[0], r, theme, style, child, cursor, viewport));
        });
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &R, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout.children().next().unwrap(), renderer, operation);
    }
    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &R, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        // a block that is closing doesn't take clicks
        if self.p > 0.5 {
            self.content.as_widget_mut().update(&mut tree.children[0], event, layout.children().next().unwrap(), cursor, renderer, clipboard, shell, viewport);
        }
    }
    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &R) -> mouse::Interaction {
        if self.p <= 0.5 {
            return mouse::Interaction::None;
        }
        self.content.as_widget().mouse_interaction(&tree.children[0], layout.children().next().unwrap(), cursor, viewport, renderer)
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &R, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, T, R>> {
        if self.p < 1.0 {
            return None;
        }
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout.children().next().unwrap(), renderer, viewport, translation)
    }
}

impl<'a, M: 'a, T: 'a, R: renderer::Renderer + 'a> From<Reveal<'a, M, T, R>> for Element<'a, M, T, R> {
    fn from(r: Reveal<'a, M, T, R>) -> Self {
        Element::new(r)
    }
}
