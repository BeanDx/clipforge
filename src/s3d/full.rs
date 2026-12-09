// "Whole match in 3D": the same 3D preview window, but rounds can be flipped through and any player
// followed, with the score and avatars (alive / dead) on top, HP at the bottom and a table on Tab.
// Round data loads when you go to the round; the map and player models stay.
use super::*;
use clipforge_core::steam_web;
use iced::widget::image;

const HV_ROUND: u32 = 100; // +i
const HV_AVA: u32 = 300; // +i
const ROUND_SEC: f64 = 115.0;

struct Row {
    id: String,
    name: String,
    team: i64,
    k: i64,
    d: i64,
    a: i64,
    adr: i64,
    money: i64,
    alive: bool,
    hp: i32,
}

impl S3d {
    fn round(&self) -> Option<&scene3d::Round> {
        self.info.as_ref()?.rounds.get(self.ri)
    }

    /// Round end without the 4 s tail
    fn round_over(&self) -> bool {
        self.round().is_some_and(|r| r.winner.is_some() && self.tick >= (r.end - 64 * 4).max(r.live) as f64)
    }

    /// Score (T, CT) at the current tick
    fn score(&self) -> (i64, i64) {
        let Some(info) = self.info.as_ref() else { return (0, 0) };
        let snap = info.snaps.get(self.ri);
        let g = |k: &str| snap.and_then(|s| s.score.get(k).copied()).unwrap_or(0);
        let (mut t, mut ct) = (g("2"), g("3"));
        if self.round_over() {
            match self.round().and_then(|r| r.winner) {
                Some(2) => t += 1,
                Some(3) => ct += 1,
                _ => {}
            }
        }
        (t, ct)
    }

    fn team_name(&self, team: i64) -> String {
        let n = self.info.as_ref().and_then(|i| i.snaps.get(self.ri)).and_then(|s| s.names.get(&team.to_string()).cloned()).unwrap_or_default();
        if n.is_empty() { if team == 2 { "T".into() } else { "CT".into() } } else { n }
    }

    /// Table at the current tick: snapshot at round start plus the round's kills up to this tick
    fn rows(&self) -> Vec<Row> {
        let (Some(d), Some(info)) = (self.data.as_ref(), self.info.as_ref()) else { return vec![] };
        let snap = info.snaps.get(self.ri);
        let played = self.ri.max(1) as i64;
        let mut out: Vec<Row> = d
            .players
            .iter()
            .map(|p| {
                let b = snap.and_then(|s| s.p.get(&p.id));
                let st = state_at(d, p, self.tick);
                Row {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    team: p.team,
                    k: b.map_or(0, |x| x.1),
                    d: b.map_or(0, |x| x.2),
                    a: b.map_or(0, |x| x.3),
                    adr: b.map_or(0, |x| x.4) / played,
                    money: b.map_or(0, |x| x.5),
                    alive: st.is_some_and(|x| x.alive),
                    hp: st.filter(|x| x.alive).and_then(|x| x.hp).unwrap_or(0),
                }
            })
            .collect();
        for k in d.kills.iter().filter(|k| k.tick as f64 <= self.tick) {
            for r in out.iter_mut() {
                if Some(&r.id) == k.a.as_ref() && k.a.as_deref() != Some(k.v.as_str()) {
                    r.k += if k.at.is_some() && k.at == k.vt { -1 } else { 1 };
                }
                if r.id == k.v {
                    r.d += 1;
                }
                if Some(&r.id) == k.assister.as_ref() {
                    r.a += 1;
                }
            }
        }
        out.sort_by(|a, b| b.k.cmp(&a.k).then(a.d.cmp(&b.d)));
        out
    }

    /// The followed player died more than 2 s ago: switch to a living teammate (like the game does)
    pub(super) fn follow_alive(&mut self) {
        if self.free.is_some() {
            return;
        }
        let Some(d) = self.data.as_ref() else { return };
        let Some(me) = self.me() else { return };
        let dead = |t: f64| state_at(d, me, t).is_some_and(|x| !x.alive);
        if !(dead(self.tick) && dead(self.tick - 128.0)) {
            return;
        }
        let team = me.team;
        let alive = |p: &&Player| state_at(d, p, self.tick).is_some_and(|x| x.alive);
        if let Some(p) = d.players.iter().filter(alive).find(|p| p.team == team).or_else(|| d.players.iter().find(alive)) {
            self.t.steamid = p.id.clone();
        }
    }
}

impl App {
    /// Match rounds are read: avatars and the first round
    pub(super) fn full_info(&mut self, r: Result<Arc<scene3d::MatchInfo>, String>) -> Task<Msg> {
        let Some(s) = self.s3d.as_mut() else { return Task::none() };
        let info = match r {
            Ok(i) if !i.rounds.is_empty() => i,
            Ok(_) => {
                s.error = Some(t!("No rounds found in the demo").into());
                return Task::none();
            }
            Err(e) => {
                s.error = Some(e);
                return Task::none();
            }
        };
        let ri = info.rounds.iter().position(|r| r.n == s.t.round).unwrap_or(0);
        let ids: Vec<String> = info.snaps.iter().flat_map(|x| x.p.keys().cloned()).collect::<std::collections::HashSet<_>>().into_iter().collect();
        s.info = Some(info);
        // Steam cuts off frequent profile requests (429): one at a time with a pause, failed ones retried later
        let avatars = Task::run(
            iced::stream::channel(4, async move |mut out: mpsc::Sender<S3Msg>| {
                let mut left = ids;
                for pass in 0..3 {
                    let mut failed = vec![];
                    for id in left {
                        let id2 = id.clone();
                        let h = crate::blocking(move || {
                            let p = steam_web::profile(&id2).ok()?;
                            steam_web::image_bytes(&p.avatar).map(image::Handle::from_bytes)
                        })
                        .await;
                        match h {
                            Some(h) => {
                                if out.send(S3Msg::Avatar(id, h)).await.is_err() {
                                    return;
                                }
                            }
                            None => failed.push(id),
                        }
                        crate::blocking(|| std::thread::sleep(std::time::Duration::from_millis(350))).await;
                    }
                    if failed.is_empty() {
                        return;
                    }
                    left = failed;
                    crate::blocking(move || std::thread::sleep(std::time::Duration::from_secs(10 * (pass + 1)))).await;
                }
            }),
            Msg::S3d,
        );
        let mut tasks = vec![avatars];
        tasks.push(self.full_round(ri));
        Task::batch(tasks)
    }

    /// Go to a round: its data loads again, the map and models stay
    pub(super) fn full_round(&mut self, i: usize) -> Task<Msg> {
        let Some(s) = self.s3d.as_mut() else { return Task::none() };
        let Some(r) = s.info.as_ref().and_then(|x| x.rounds.get(i)).cloned() else { return Task::none() };
        if let Some(h) = s.job.take() {
            h.abort();
        }
        if let Some(x) = &s.sfx {
            x.stop();
        }
        s.ri = i;
        s.t.round = r.n;
        s.t.start = r.start;
        s.t.end = r.end;
        s.t.kills.clear();
        s.t.reload = s.map.is_some();
        s.t.have = s.models.keys().cloned().collect();
        // from the end of freeze time minus 3 s, so the buy is visible when rewinding
        s.tick = (r.live - 64 * 3).max(r.start) as f64;
        s.data = None;
        s.flights = Arc::new(vec![]);
        s.voice = None;
        s.error = None;
        s.stage = t!("Round {n}...", n = r.n);
        s.last = None;
        let (task, h) = Task::run(load(s.t.clone()), Msg::S3d).abortable();
        s.job = Some(h);
        task
    }

    /// Player avatar from Steam; until it arrives, the nick's first letter in the team color
    fn full_ava<'a>(&self, s: &'a S3d, id: &str, name: &str, team: i64, size: f32, alive: bool) -> Element<'a, Msg> {
        let tc = if team == 2 { T_COLOR } else { CT_COLOR };
        let inner: Element<Msg> = match s.avatars.get(id) {
            Some(h) => image(h.clone()).width(size).height(size).opacity(if alive { 1.0_f32 } else { 0.28 }).into(),
            None => container(text(name.chars().next().unwrap_or('?').to_uppercase().to_string()).font(MONO_B).size(size * 0.45).color(if alive { Color::WHITE } else { col(DIM) }))
                .center_x(size)
                .center_y(size)
                .style(move |_| crate::bg(ca(tc, if alive { 0.35 } else { 0.1 })))
                .into(),
        };
        let followed = s.t.steamid == id;
        container(inner)
            .padding(2)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba8(7, 9, 13, 0.8))),
                border: Border { color: if followed { col(ME_COLOR) } else { ca(tc, if alive { 0.9 } else { 0.25 }) }, width: if followed { 2.0 } else { 1.0 }, radius: 4.0.into() },
                ..Default::default()
            })
            .into()
    }

    /// Top: CT avatars, score and round time, T avatars
    pub(super) fn full_top<'a>(&self, s: &'a S3d) -> Element<'a, Msg> {
        let rows = {
            let mut r = s.rows();
            r.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            r
        };
        let side = |team: i64| {
            let mut line = row![].spacing(5).align_y(iced::Alignment::Center);
            for (i, p) in rows.iter().enumerate().filter(|(_, p)| p.team == team) {
                let id = H::S3(HV_AVA + i as u32);
                let a = self.full_ava(s, &p.id, &p.name, team, 30.0, p.alive);
        // HP bar under the avatar
                let hp = p.hp.clamp(0, 100) as f32 / 100.0;
                let tc = if team == 2 { T_COLOR } else { CT_COLOR };
                let bar = container(container(Space::new()).width(Length::FillPortion((hp * 100.0) as u16 + 1)).height(3).style(move |_| crate::bg(col(tc))))
                    .width(34)
                    .height(3)
                    .style(|_| crate::bg(white(0.08)));
                let cell = iced::widget::column![a, if p.alive { bar } else { container(Space::new()).width(34).height(3) }].spacing(2).align_x(iced::Alignment::Center);
                line = line.push(mouse_area(cell).on_press(Msg::S3d(S3Msg::Spec(p.id.clone()))).on_enter(Msg::Hover(id, true)).on_exit(Msg::Hover(id, false)).interaction(mouse::Interaction::Pointer));
            }
            line
        };
        let (t, ct) = s.score();
        let clock = match s.round() {
            Some(r) if s.round_over() => match r.winner {
                Some(2) => (t!("{team} win", team = s.team_name(2)), col(T_COLOR)),
                _ => (t!("{team} win", team = s.team_name(3)), col(CT_COLOR)),
            },
            Some(r) if s.tick < r.live as f64 => {
                let left = ((r.live as f64 - s.tick) / TICKRATE).ceil().max(0.0) as i64;
            (t!("buy time 0:{left}", left = format!("{left:02}")), col(TEAL))
            }
            Some(r) => {
                let left = (ROUND_SEC - (s.tick - r.live as f64) / TICKRATE).max(0.0) as i64;
                (format!("{}:{:02}", left / 60, left % 60), Color::WHITE)
            }
            None => (String::new(), col(DIM)),
        };
        let mid = iced::widget::column![
            row![
                text(ct.to_string()).font(MONO_B).size(22).color(col(CT_COLOR)),
                text(":").font(MONO_B).size(18).color(col(DIM)),
                text(t.to_string()).font(MONO_B).size(22).color(col(T_COLOR)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            text(clock.0).font(MONO).size(11).color(clock.1),
        ]
        .align_x(iced::Alignment::Center)
        .spacing(0);
        let mid = container(mid).padding([4, 14]).style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba8(7, 9, 13, 0.82))),
            border: Border { radius: 8.0.into(), ..Default::default() },
            ..Default::default()
        });
        let bar = row![side(3), mid, side(2)].spacing(10).align_y(iced::Alignment::Center);
        container(bar).width(Length::Fill).center_x(Length::Fill).padding(10).into()
    }

    /// Bottom center: who we follow, HP and weapon
    pub(super) fn full_hud<'a>(&self, s: &'a S3d) -> Element<'a, Msg> {
        let (Some(d), Some(me)) = (s.data.as_ref(), s.me()) else { return Space::new().into() };
        let Some(st) = state_at(d, me, s.tick) else { return Space::new().into() };
        let tc = if me.team == 2 { T_COLOR } else { CT_COLOR };
        let hp = if st.alive { st.hp.unwrap_or(0) } else { 0 };
        let hp_c = if hp > 50 { Color::WHITE } else if hp > 20 { col(0xffc857) } else { col(RED) };
        let money = s.info.as_ref().and_then(|i| i.snaps.get(s.ri)).and_then(|x| x.p.get(&me.id)).map(|x| x.5);
        let mut r = row![
            text("✚").size(16).color(hp_c),
            text(hp.to_string()).font(MONO_B).size(26).color(hp_c),
            text(me.name.clone()).font(UI_M).size(14).color(col(tc)),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);
        if let Some(w) = s.held() {
            r = r.push(text(w).font(MONO).size(12).color(col(TEXT)));
        }
        if let Some(m) = money {
            r = r.push(text(format!("${m}")).font(MONO).size(12).color(col(0x7fd98a)));
        }
        if !st.alive {
            r = r.push(text(t!("dead")).font(MONO_B).size(12).color(col(RED)));
        }
        let b = container(r).padding([5, 14]).style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba8(7, 9, 13, 0.8))),
            border: Border { radius: 8.0.into(), ..Default::default() },
            ..Default::default()
        });
        container(b).width(Length::Fill).height(Length::Fill).center_x(Length::Fill).align_y(iced::Alignment::End).padding(Padding { bottom: 34.0, ..Padding::ZERO }).into()
    }

    /// Table on Tab: both teams, K / D / A / ADR / money, click to follow
    pub(super) fn full_board<'a>(&self, s: &'a S3d) -> Element<'a, Msg> {
        let rows = s.rows();
        let (t, ct) = s.score();
        let mut c = iced::widget::column![].spacing(10).width(620);
        for (team, score) in [(3i64, ct), (2, t)] {
            let tc = if team == 2 { T_COLOR } else { CT_COLOR };
            let cell = |v: String, w: f32, c: Color| container(text(v).font(MONO).size(12.5).color(c)).width(w).align_x(iced::Alignment::End);
            let head = row![
                text(score.to_string()).font(MONO_B).size(20).color(col(tc)),
                text(s.team_name(team)).font(UI_M).size(14).color(col(tc)),
                space::horizontal(),
                cell("K".into(), 40.0, col(DIM)),
                cell("D".into(), 40.0, col(DIM)),
                cell("A".into(), 40.0, col(DIM)),
                cell("ADR".into(), 50.0, col(DIM)),
                cell("$".into(), 70.0, col(DIM)),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center);
            let mut tbl = iced::widget::column![head].spacing(3);
            for (i, p) in rows.iter().enumerate().filter(|(_, p)| p.team == team) {
                let id = H::S3(HV_AVA + 50 + i as u32);
                let h = self.hv(id);
                let fg = if p.alive { Color::WHITE } else { col(DIM) };
                let line = row![
                    self.full_ava(s, &p.id, &p.name, team, 24.0, p.alive),
                    text(p.name.clone()).font(UI_M).size(13).color(if s.t.steamid == p.id { col(ME_COLOR) } else { fg }),
                    space::horizontal(),
                    cell(p.k.to_string(), 40.0, fg),
                    cell(p.d.to_string(), 40.0, fg),
                    cell(p.a.to_string(), 40.0, fg),
                    cell(p.adr.to_string(), 50.0, fg),
                    cell(format!("${}", p.money), 70.0, col(0x7fd98a)),
                ]
                .spacing(10)
                .align_y(iced::Alignment::Center);
                let line = container(line).padding([3, 8]).style(move |_| container::Style {
                    background: Some(Background::Color(mix(ca(tc, 0.06), ca(tc, 0.16), h))),
                    border: Border { radius: 5.0.into(), ..Default::default() },
                    ..Default::default()
                });
                tbl = tbl.push(mouse_area(line).on_press(Msg::S3d(S3Msg::Spec(p.id.clone()))).on_enter(Msg::Hover(id, true)).on_exit(Msg::Hover(id, false)).interaction(mouse::Interaction::Pointer));
            }
            c = c.push(tbl);
        }
        let panel = container(c).padding(16).style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba8(10, 12, 17, 0.92))),
            border: Border { color: col(LINE_HI), width: 1.0, radius: 12.0.into() },
            ..Default::default()
        });
        container(panel).width(Length::Fill).height(Length::Fill).center_x(Length::Fill).center_y(Length::Fill).into()
    }

    /// Round strip: color shows who won, click to go there
    pub(super) fn full_rounds<'a>(&self, s: &'a S3d) -> Element<'a, Msg> {
        let Some(info) = s.info.as_ref() else { return Space::new().into() };
        let mut r = row![text(t!("rounds")).font(MONO).size(11).color(col(DIM))].spacing(4).align_y(iced::Alignment::Center);
        for (i, x) in info.rounds.iter().enumerate() {
            let id = H::S3(HV_ROUND + i as u32);
            let h = self.hv(id);
            let on = i == s.ri;
            let wc = match x.winner {
                Some(2) => Some(T_COLOR),
                Some(3) => Some(CT_COLOR),
                _ => None,
            };
            let b = container(text(x.n.to_string()).font(MONO_B).size(11).color(if on { Color::WHITE } else { mix(col(TEXT), Color::WHITE, h) })).center_x(28).center_y(22).style(move |_| container::Style {
                background: Some(Background::Color(match wc {
                    Some(c) => ca(c, if on { 0.55 } else { 0.18 + 0.15 * h }),
                    None => white(0.04 + 0.04 * h),
                })),
                border: Border { color: if on { col(ACC) } else { Color::TRANSPARENT }, width: if on { 1.5 } else { 0.0 }, radius: 5.0.into() },
                ..Default::default()
            });
            r = r.push(mouse_area(b).on_press(Msg::S3d(S3Msg::Round(i))).on_enter(Msg::Hover(id, true)).on_exit(Msg::Hover(id, false)).interaction(mouse::Interaction::Pointer));
            // side switch (MR12)
            if x.n == 12 {
                r = r.push(container(Space::new()).width(1).height(18).style(|_| crate::bg(col(LINE_HI))));
            }
        }
        iced::widget::scrollable(r).direction(iced::widget::scrollable::Direction::Horizontal(iced::widget::scrollable::Scrollbar::new().width(3).scroller_width(3))).into()
    }
}
