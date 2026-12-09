// A row of equal-width columns where every card stretches to the tallest one, like CSS grid with
// align-items: stretch. A plain iced row can't do that: inside a scrollable cards size to their
// content and neighbors end up with different heights.
use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector};

pub struct Equal<'a, M, T, R> {
    items: Vec<Element<'a, M, T, R>>,
    spacing: f32,
    /// column width fractions; empty means equal
    weights: Vec<f32>,
}

    /// Children must be Shrink in height: their height is set here via the min constraint
pub fn equal<'a, M, T, R>(items: Vec<Element<'a, M, T, R>>, spacing: f32) -> Equal<'a, M, T, R> {
    Equal { items, spacing, weights: Vec::new() }
}

impl<'a, M, T, R> Equal<'a, M, T, R> {
    pub fn weights(mut self, w: &[f32]) -> Self {
        self.weights = w.to_vec();
        self
    }
}

impl<'a, M, T, R: renderer::Renderer> Widget<M, T, R> for Equal<'a, M, T, R> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }
    fn children(&self) -> Vec<Tree> {
        self.items.iter().map(Tree::new).collect()
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.items);
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &R, limits: &Limits) -> Node {
        let n = self.items.len().max(1) as f32;
        let total = limits.max().width;
        let free = (total - self.spacing * (n - 1.0)).max(0.0);
        let sum: f32 = (0..self.items.len()).map(|i| self.weights.get(i).copied().unwrap_or(1.0)).sum::<f32>().max(1e-6);
        let ws: Vec<f32> = (0..self.items.len()).map(|i| (free * self.weights.get(i).copied().unwrap_or(1.0) / sum).floor()).collect();
        let max_h = limits.max().height;
        // first pass: natural height of each card
        let mut h: f32 = 0.0;
        for (i, (item, t)) in self.items.iter_mut().zip(tree.children.iter_mut()).enumerate() {
            let node = item.as_widget_mut().layout(t, renderer, &Limits::new(Size::new(ws[i], 0.0), Size::new(ws[i], max_h)));
            h = h.max(node.size().height);
        }
        // second pass: everyone up to the tallest
        let mut nodes = Vec::with_capacity(self.items.len());
        let mut x = 0.0;
        for (i, (item, t)) in self.items.iter_mut().zip(tree.children.iter_mut()).enumerate() {
            let node = item.as_widget_mut().layout(t, renderer, &Limits::new(Size::new(ws[i], h), Size::new(ws[i], h)));
            nodes.push(node.move_to(Point::new(x, 0.0)));
            x += ws[i] + self.spacing;
        }
        Node::with_children(Size::new(total, h), nodes)
    }
    fn draw(&self, tree: &Tree, renderer: &mut R, theme: &T, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        for ((item, t), l) in self.items.iter().zip(&tree.children).zip(layout.children()) {
            item.as_widget().draw(t, renderer, theme, style, l, cursor, viewport);
        }
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &R, operation: &mut dyn Operation) {
        for ((item, t), l) in self.items.iter_mut().zip(tree.children.iter_mut()).zip(layout.children()) {
            item.as_widget_mut().operate(t, l, renderer, operation);
        }
    }
    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &R, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        for ((item, t), l) in self.items.iter_mut().zip(tree.children.iter_mut()).zip(layout.children()) {
            item.as_widget_mut().update(t, event, l, cursor, renderer, clipboard, shell, viewport);
        }
    }
    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &R) -> mouse::Interaction {
        self.items
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((item, t), l)| item.as_widget().mouse_interaction(t, l, cursor, viewport, renderer))
            .max()
            .unwrap_or_default()
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &R, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, T, R>> {
        overlay::from_children(&mut self.items, tree, layout, renderer, viewport, translation)
    }
}

impl<'a, M: 'a, T: 'a, R: renderer::Renderer + 'a> From<Equal<'a, M, T, R>> for Element<'a, M, T, R> {
    fn from(e: Equal<'a, M, T, R>) -> Self {
        Element::new(e)
    }
}
