// Shifts content when drawing without affecting layout, like CSS transform: translate()
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::{Background, Border, Color, Element, Event, Length, Rectangle, Size, Vector};

pub struct Shift<'a, M, T, R> {
    content: Element<'a, M, T, R>,
    offset: Vector,
    /// a layer of this color over the content: as it fades, the content fades in (iced has no group opacity)
    veil: Option<(Color, f32)>,
}

pub fn shift<'a, M, T, R>(content: impl Into<Element<'a, M, T, R>>, offset: Vector) -> Shift<'a, M, T, R> {
    Shift { content: content.into(), offset, veil: None }
}

impl<'a, M, T, R> Shift<'a, M, T, R> {
    /// Veil color (its alpha is how covered the content is) and corner radius
    pub fn veil(mut self, c: Color, radius: f32) -> Self {
        if c.a > 0.004 {
            self.veil = Some((c, radius));
        }
        self
    }
}

impl<'a, M, T, R: renderer::Renderer> Widget<M, T, R> for Shift<'a, M, T, R> {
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
    fn layout(&mut self, tree: &mut Tree, renderer: &R, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }
    fn draw(&self, tree: &Tree, renderer: &mut R, theme: &T, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let off = self.offset;
        renderer.with_translation(off, |r| {
            self.content.as_widget().draw(&tree.children[0], r, theme, style, layout, cursor, viewport);
        });
        if let Some((c, radius)) = self.veil {
            let b = layout.bounds() + off;
            // its own layer, so it covers the text too (inside one layer text is drawn over quads)
            renderer.with_layer(b.expand(1.0), |r| {
                r.fill_quad(renderer::Quad { bounds: b, border: Border { radius: radius.into(), ..Default::default() }, ..Default::default() }, Background::Color(c));
            });
        }
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &R, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }
    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &R, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
    }
    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &R) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &R, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, T, R>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation + self.offset)
    }
}

impl<'a, M: 'a, T: 'a, R: renderer::Renderer + 'a> From<Shift<'a, M, T, R>> for Element<'a, M, T, R> {
    fn from(s: Shift<'a, M, T, R>) -> Self {
        Element::new(s)
    }
}
