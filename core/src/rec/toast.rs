// Render summary. Only the data lives here, the app window shows it.
use super::host::{Ev, Sink};

#[derive(Debug, Clone)]
pub struct ToastClip {
    pub path: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct ToastData {
    pub clips: Vec<ToastClip>,
    pub hlae: String,
    pub out: String,
    pub note: Option<ToastNote>,
}

#[derive(Debug, Clone)]
pub struct ToastNote {
    pub tag: String,
    pub title: String,
    pub sub: String,
    pub action: String,
}

pub fn note(app: &Sink, note: ToastNote) {
    app(Ev::Note(note));
}

pub fn show(app: &Sink, data: ToastData) {
    app(Ev::Toast(data));
}
