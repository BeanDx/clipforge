// App updates: checked shortly after start and every 6 hours. A new version shows a card at the
// bottom of the sidebar; "Update" downloads the signed installer, runs it quietly and closes the app,
// the installer starts the new version.
use crate::{App, H, Msg, blocking, ca, col, mix, white};
use crate::{ACC, DIM, MONO, RED, TEXT, UI_M};
use clipforge_core::update::{self, Release};
use iced::widget::{Space, column, container, mouse_area, row, text};
use iced::{Background, Border, Color, Element, Length, Task, mouse};
use std::sync::Mutex;
use std::time::Duration;

const HV_GO: u32 = 0;
const HV_CHECK: u32 = 1;

/// MB done, MB total of the running download
static LOADED: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));

#[derive(Debug, Clone, Default, PartialEq)]
pub enum UpState {
    #[default]
    Idle,
    Checking,
    /// checked by hand and there's nothing new
    Latest,
    Loading,
    Err(String),
}

#[derive(Default)]
pub struct UpUi {
    pub rel: Option<Release>,
    pub state: UpState,
    loaded: (f64, f64),
}

#[derive(Debug, Clone)]
pub enum UMsg {
    Check,
    /// true when the user pressed the button (then "you're up to date" is shown)
    Checked(bool, Result<Option<Release>, String>),
    Install,
    Poll,
    Ready(Result<std::path::PathBuf, String>),
}

impl App {
    pub(crate) fn update_check(&mut self, manual: bool) -> Task<Msg> {
        if matches!(self.upd.state, UpState::Checking | UpState::Loading) {
            return Task::none();
        }
        if manual {
            self.upd.state = UpState::Checking;
        }
        Task::perform(blocking(update::check), move |r| Msg::Upd(UMsg::Checked(manual, r)))
    }

    pub(crate) fn upd_update(&mut self, m: UMsg) -> Task<Msg> {
        let u = &mut self.upd;
        match m {
            UMsg::Check => return self.update_check(true),
            UMsg::Checked(manual, r) => match r {
                Ok(Some(rel)) => {
                    u.rel = Some(rel);
                    u.state = UpState::Idle;
                }
                Ok(None) => u.state = if manual { UpState::Latest } else { UpState::Idle },
                // a failed background check stays quiet
                Err(e) => u.state = if manual { UpState::Err(e) } else { UpState::Idle },
            },
            UMsg::Install => {
                let Some(rel) = u.rel.clone() else { return Task::none() };
                if u.state == UpState::Loading {
                    return Task::none();
                }
                u.state = UpState::Loading;
                u.loaded = (0.0, 0.0);
                if let Ok(mut l) = LOADED.lock() {
                    *l = (0.0, 0.0);
                }
                return Task::perform(
                    blocking(move || {
                        update::download(&rel, &|got, total| {
                            if let Ok(mut l) = LOADED.lock() {
                                *l = (got, total);
                            }
                        })
                    }),
                    |r| Msg::Upd(UMsg::Ready(r)),
                );
            }
            UMsg::Poll => u.loaded = LOADED.lock().map(|l| *l).unwrap_or_default(),
            UMsg::Ready(Ok(setup)) => match update::install(&setup) {
                Ok(()) => return iced::exit(),
                Err(e) => u.state = UpState::Err(e),
            },
            UMsg::Ready(Err(e)) => u.state = UpState::Err(e),
        }
        Task::none()
    }

    pub(crate) fn upd_sub(&self) -> iced::Subscription<Msg> {
        let mut subs = vec![iced::time::every(Duration::from_secs(6 * 3600)).map(|_| Msg::Upd(UMsg::Check))];
        if self.upd.state == UpState::Loading {
            subs.push(iced::time::every(Duration::from_millis(150)).map(|_| Msg::Upd(UMsg::Poll)));
        }
        iced::Subscription::batch(subs)
    }

    fn upd_btn<'a>(&self, id: u32, label: String, msg: Msg) -> Element<'a, Msg> {
        let h = self.hv(H::Up(id));
        let b = container(text(label).font(UI_M).size(12.5).color(mix(col(crate::INK_DARK), Color::BLACK, h * 0.3)))
            .padding([6, 12])
            .style(move |_| container::Style {
                background: Some(crate::grad(1.0)),
                border: Border { radius: 8.0.into(), ..Default::default() },
                ..Default::default()
            });
        mouse_area(crate::shift::shift(b, iced::Vector::new(0.0, -h)))
            .on_press(msg)
            .on_enter(Msg::Hover(H::Up(id), true))
            .on_exit(Msg::Hover(H::Up(id), false))
            .interaction(mouse::Interaction::Pointer)
            .into()
    }

    /// Card at the bottom of the sidebar while a new version is out
    pub(crate) fn update_card(&self) -> Option<Element<'_, Msg>> {
        let u = &self.upd;
        let rel = u.rel.as_ref()?;
        let p = self.ease((5, H::Up(99)), true, 0.45);
        let mut c = column![
            text(t!("Update {v}", v = rel.version.clone())).font(UI_M).size(13.5).color(Color::WHITE),
        ]
        .spacing(8);
        match &u.state {
            UpState::Loading => {
                let (got, total) = u.loaded;
                let f = if total > 0.0 { (got / total).clamp(0.0, 1.0) as f32 } else { 0.05 };
                let n = (f * 1000.0).round().max(1.0) as u16;
                let fill = container(Space::new()).width(Length::FillPortion(n)).height(3).style(|_| container::Style { background: Some(crate::grad(1.0)), ..Default::default() });
                let bar = container(row![fill, Space::new().width(Length::FillPortion(1000u16.saturating_sub(n).max(1)))]).width(Length::Fill).style(|_| crate::bg(white(0.08)));
                let mb = if total > 0.0 { format!("{got:.0} / {total:.0} MB") } else { format!("{got:.0} MB") };
                c = c.push(bar).push(text(t!("downloading · {mb}", mb)).font(MONO).size(10.5).color(col(DIM)));
            }
            UpState::Err(e) => {
                c = c.push(text(e.clone()).font(MONO).size(10.5).color(col(RED))).push(self.upd_btn(HV_GO, t!("Try again").into(), Msg::Upd(UMsg::Install)));
            }
            _ => {
                c = c.push(text(t!("restarts the app, takes a few seconds")).font(MONO).size(10.5).color(col(DIM))).push(self.upd_btn(HV_GO, t!("Update").into(), Msg::Upd(UMsg::Install)));
            }
        }
        let card = container(c).padding([12, 14]).width(Length::Fill).style(|_| container::Style {
            background: Some(Background::Color(ca(ACC, 0.08))),
            border: Border { color: ca(ACC, 0.4), width: 1.0, radius: 12.0.into() },
            ..Default::default()
        });
        Some(crate::shift::shift(card, iced::Vector::new(0.0, (1.0 - p) * 12.0)).veil(Color { a: 1.0 - p, ..col(crate::BG) }, 12.0).into())
    }

    /// Line in Settings → About: check by hand and what came of it
    pub(crate) fn update_line(&self) -> Element<'_, Msg> {
        let u = &self.upd;
        let (msg, c) = match (&u.state, &u.rel) {
            (UpState::Checking, _) => (t!("checking...").to_string(), col(DIM)),
            (UpState::Loading, _) => (t!("downloading the update...").to_string(), col(ACC)),
            (UpState::Err(e), _) => (e.clone(), col(RED)),
            (_, Some(r)) => (t!("version {v} is out, the Update button is in the sidebar", v = r.version.clone()), col(ACC)),
            (UpState::Latest, None) => (t!("this is the latest version").to_string(), col(TEXT)),
            _ => (String::new(), col(DIM)),
        };
        row![
            text(msg).font(MONO).size(11.5).color(c).width(Length::Fill),
            self.chip_btn(H::Up(HV_CHECK), t!("Check for updates"), Msg::Upd(UMsg::Check)),
        ]
        .spacing(16)
        .align_y(iced::Alignment::Center)
        .padding(iced::Padding { top: 10.0, ..iced::Padding::ZERO })
        .into()
    }
}
