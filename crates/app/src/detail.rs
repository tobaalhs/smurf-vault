//! Panel de detalle de la cuenta elegida: encabezado (avatar con marco, nombre, chips), pestañas
//! (Resumen, Historial, Progreso, Campeones) y acciones (Jugar, Editar, Actualizar).
//! Medidas y colores sacados de styles.css de la versión Electron.
use crate::assets;
use crate::main_screen::{MainScreen, Tab};
use crate::theme::{palette, Palette};
use crate::ui::{self, alpha, hex};
use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{h_flex, v_flex, Icon, IconName, Sizable, WindowExt};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use sv_core::gamedata::GameData;
use sv_core::local::LpPoint;
use sv_core::matches::Match;
use sv_core::model::{Account, Rank};
use sv_core::ranks::{lp_delta, rank_label};

/// Separa las letras con un espacio finito (el letter-spacing del CSS).
fn spaced(text: &str) -> String {
    text.chars().map(String::from).collect::<Vec<_>>().join("\u{200A}")
}

/// Colores de puesto en TFT: oro, plata, bronce y gris para el 4.º.
fn place_color(place: Option<i64>, p: &Palette) -> Hsla {
    match place {
        Some(1) => hex(0xf0c75e),
        Some(2) => hex(0xcfd8e2),
        Some(3) => hex(0xd08a5c),
        Some(4) => hex(0x8e98a8),
        _ => p.muted,
    }
}

/// Color del resultado de una partida.
pub(crate) fn result_color(m: &Match, p: &Palette) -> Hsla {
    if m.is_remake() {
        p.muted
    } else if m.mode == "tft" {
        place_color(m.placement, p)
    } else if m.win {
        p.win
    } else {
        p.loss
    }
}

/// Título chico en mayúsculas (SOLO/DÚO, ÚLTIMAS DE LOL, USUARIO…).
pub(crate) fn caps(text: &str, p: &Palette) -> Div {
    div().text_size(px(10.5)).font_weight(FontWeight::BOLD).text_color(p.muted).child(text.to_uppercase())
}

fn delta_badge(points: Option<&Vec<LpPoint>>, p: &Palette) -> Option<Div> {
    let (diff, from, to) = lp_delta(points?)?;
    if diff == 0 {
        return None;
    }
    let up = diff > 0;
    let text = if from.tier != to.tier || from.division != to.division {
        format!("{} de {}", if up { "Subió" } else { "Bajó" }, rank_label(&from.tier, &from.division))
    } else {
        format!("{}{} LP", if up { "+" } else { "−" }, diff.abs())
    };
    Some(div().font_weight(FontWeight::SEMIBOLD).text_color(if up { p.ok } else { p.loss }).child(format!("{} {text}", if up { "▲" } else { "▼" })))
}

fn rank_card(title: &'static str, r: Option<&Rank>, lp: Option<&Vec<LpPoint>>, p: &Palette) -> Div {
    let base = h_flex()
        .gap(px(12.))
        .w_full()
        .min_w_0()
        .px(px(14.))
        .py(px(12.))
        .rounded(px(12.))
        .bg(alpha(p.surface, 0.74))
        .border_1()
        .border_color(p.border);
    let Some(r) = r else {
        return base.opacity(0.65).child(
            v_flex().gap(px(2.)).py(px(8.)).child(caps(title, p)).child(div().text_size(px(17.)).font_weight(FontWeight::BOLD).text_color(p.muted).child("Sin rango")),
        );
    };
    let games = r.wins + r.losses;
    let wr = if games > 0 { (r.wins as f32 / games as f32 * 100.).round() as i64 } else { 0 };
    base.child(img(ui::rank_emblem(r)).size(px(60.)).mx(px(-4.)).my(px(-8.)).object_fit(ObjectFit::Contain)).child(
        v_flex()
            .flex_1()
            .min_w_0()
            .child(caps(title, p))
            .child(
                h_flex()
                    .items_baseline()
                    .child(div().text_size(px(17.)).font_weight(FontWeight::BOLD).text_color(ui::tier_color(Some(&r.tier))).child(rank_label(&r.tier, &r.division)))
                    .child(div().ml(px(5.)).text_size(px(12.5)).font_weight(FontWeight::MEDIUM).text_color(p.text_2).child(format!("{} LP", r.lp))),
            )
            .child(
                h_flex()
                    .gap(px(6.))
                    .mt(px(1.))
                    .text_size(px(11.5))
                    .text_color(p.muted)
                    .child(if games > 0 { format!("{}V {}D · {wr}%", r.wins, r.losses) } else { "Sin partidas".into() })
                    .children(delta_badge(lp, p)),
            )
            .child(
                div()
                    .mt(px(5.))
                    .h(px(3.))
                    .w_full()
                    .rounded_full()
                    .bg(hsla(0., 0., 1., 0.08))
                    .child(div().h_full().w(relative(wr as f32 / 100.)).rounded_full().bg(if wr >= 50 { p.ok } else { p.muted })),
            ),
    )
}

/// Miniatura de una partida: el campeón (LoL) o el puesto sobre la minileyenda (TFT).
pub(crate) fn mini_match(m: &Match, game: &GameData, p: &Palette) -> Div {
    let color = result_color(m, p);
    let base = div().relative().size(px(32.)).flex_none().rounded(px(7.)).overflow_hidden().bg(p.surface_3);
    if m.mode == "tft" {
        let legend = m.companion.as_deref().and_then(|c| game.companion_url(c));
        let number = div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .text_color(if legend.is_some() { hex(0xffffff) } else if m.placement.unwrap_or(9) <= 4 { color } else { p.muted })
            .font_weight(FontWeight::BOLD)
            .text_size(px(13.))
            .child(m.placement.map(|x| x.to_string()).unwrap_or_else(|| "?".into()));
        return match legend {
            Some(url) => base
                .child(img(url).absolute().inset_0().size_full().object_fit(ObjectFit::Cover).opacity(0.5))
                .child(div().absolute().inset_0().bg(alpha(color, 0.5)).border_2().border_color(color).rounded(px(7.)))
                .child(number),
            None => base.bg(alpha(color, 0.14)).child(number).child(div().absolute().left_0().right_0().bottom_0().h(px(3.)).bg(color)),
        };
    }
    base.when_some(m.champ, |d, c| d.child(img(ui::champion_icon_url(c)).size_full().object_fit(ObjectFit::Cover)))
        .child(div().absolute().left_0().right_0().bottom_0().h(px(3.)).bg(color))
}

/// Paralelogramo inclinado (como skewX(-11deg)) con esquinas redondeadas, para el botón Jugar.
fn skewed_path(o: Point<Pixels>, w: f32, h: f32, r: f32) -> Option<Path> {
    let k = 0.194_380_3 * h / 2.;
    let at = |x: f32, y: f32| point(o.x + px(x), o.y + px(y));
    let pts = [at(k, 0.), at(w + k, 0.), at(w - k, h), at(-k, h)];
    let mut b = PathBuilder::fill();
    for i in 0..4 {
        let (prev, c, next) = (pts[(i + 3) % 4], pts[i], pts[(i + 1) % 4]);
        let toward = |to: Point<Pixels>| {
            let (dx, dy) = (f32::from(to.x - c.x), f32::from(to.y - c.y));
            let len = (dx * dx + dy * dy).sqrt().max(0.001);
            point(c.x + px(dx / len * r), c.y + px(dy / len * r))
        };
        if i == 0 {
            b.move_to(toward(prev));
        } else {
            b.line_to(toward(prev));
        }
        b.curve_to(toward(next), c);
    }
    b.close();
    b.build().ok()
}

fn play_triangle(o: Point<Pixels>, size: f32) -> Option<Path> {
    let mut b = PathBuilder::fill();
    b.move_to(point(o.x + px(size * 0.18), o.y));
    b.line_to(point(o.x + px(size * 0.95), o.y + px(size / 2.)));
    b.line_to(point(o.x + px(size * 0.18), o.y + px(size)));
    b.close();
    b.build().ok()
}

impl MainScreen {
    fn toggle_favorite(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let result = self.vault.update(cx, |v, cx| {
            let fav = v.store.data().and_then(|d| d.account(&id)).is_some_and(|a| a.is_favorite());
            v.change(cx, |s| s.set_favorite(&id, !fav))
        });
        match result {
            Ok(()) => crate::sounds::pop(),
            Err(e) => window.push_notification(Notification::error(e), cx),
        }
    }

    fn hero(&self, a: &Account, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let frame = ui::crest_frame(a);
        let space = frame.as_ref().map(|(_, _, s)| *s).unwrap_or(10.);
        let ban = ui::ban_info(a);
        let id = a.id.clone();
        let framed = frame.is_some();

        // Orden de dibujo: el ícono, encima el marco y encima de todo el nivel.
        let avatar = div()
            .relative()
            .size(px(92.))
            .flex_none()
            .when(framed, |d| d.ml(px(64.)).mr(px(58.)))
            .child(ui::avatar_circle(a, 92., framed, cx))
            .when_some(frame, |d, (src, b, _)| {
                d.child(img(src).absolute().left(b.origin.x).top(b.origin.y).w(b.size.width).h(b.size.height).object_fit(ObjectFit::Contain))
            })
            .when_some(ui::shown_level(a), |d, lvl| d.child(ui::level_badge(lvl, 92., cx)));

        let name = h_flex().items_baseline().min_w_0().map(|d| {
            if a.game_name.is_empty() {
                d.child(div().truncate().child(if a.label.is_empty() { a.username.clone() } else { a.label.clone() }))
            } else {
                d.child(div().flex_shrink_0().max_w_full().truncate().child(a.game_name.clone()))
                    .child(div().min_w_0().truncate().text_size(px(26.9)).font_weight(FontWeight::MEDIUM).text_color(p.text_2).child(format!("#{}", a.tag_line)))
            }
        });

        let chip = |text: String, fg: Hsla, bg: Hsla, border: Hsla| ui::chip(text, fg, bg, border).h(px(23.)).py_0();
        let chips = h_flex()
            .gap(px(6.))
            .mt(px(9.))
            .flex_wrap()
            .when(!a.server.is_empty(), |d| d.child(chip(a.server.clone(), p.text_2, alpha(p.surface, 0.78), p.border_strong)))
            .when(!a.label.is_empty(), |d| d.child(chip(a.label.clone(), p.gold_hi, alpha(p.gold, 0.12), alpha(p.gold, 0.3))))
            // Sin contraseña, Jugar no puede iniciar sesión solo: se avisa.
            .when(a.password.is_empty(), |d| d.child(chip("Sin contraseña".into(), p.gold_hi, alpha(p.gold, 0.08), alpha(p.gold, 0.35))))
            .when_some(ban, |d, (text, _, _)| {
                d.child(chip(text, p.loss, alpha(p.loss, 0.12), alpha(p.loss, 0.4)).child(Icon::new(IconName::Ban).size(px(12.))).flex_row_reverse())
            });

        let fav = a.is_favorite();
        h_flex()
            .gap(px(22.))
            .pt(px(space))
            .child(avatar)
            .child(v_flex().flex_1().min_w_0().child(div().text_size(px(32.)).font_weight(FontWeight(750.)).text_color(p.text).child(name)).child(chips))
            .child(
                div()
                    .id("fav")
                    .self_start()
                    .size(px(38.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(if fav { alpha(p.gold, 0.5) } else { p.border_strong })
                    .bg(alpha(p.surface, 0.7))
                    .cursor_pointer()
                    .hover(|s| s.border_color(alpha(p.gold, 0.45)))
                    .child(Icon::new(if fav { IconName::StarFill } else { IconName::Star }).text_color(if fav { p.gold } else { p.muted }))
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(if fav { "Quitar de favoritas" } else { "Favorita: queda siempre arriba" }).build(window, cx)
                    })
                    .on_click(cx.listener(move |this, _, window, cx| this.toggle_favorite(id.clone(), window, cx))),
            )
    }

    fn tabs(&self, a: &Account, count: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let underline = ui::account_tier_color(a);
        let tab = |t: Tab, label: &'static str, badge: Option<usize>, cx: &mut Context<Self>| {
            let on = self.tab == t;
            div()
                .id(label)
                .relative()
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(12.))
                .pt(px(8.))
                .pb(px(10.))
                .cursor_pointer()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if on { p.text } else { p.text_2 })
                .hover(|s| s.text_color(p.text))
                .child(label)
                .when_some(badge.filter(|n| *n > 0), |d, n| {
                    d.child(div().px(px(6.)).rounded_full().bg(p.surface_3).text_size(px(11.)).text_color(p.text_2).child(n.to_string()))
                })
                .when(on, |d| d.child(div().absolute().left(px(10.)).right(px(10.)).bottom(px(-1.)).h(px(2.)).rounded(px(2.)).bg(underline)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.tab != t {
                        this.tab = t;
                        cx.notify();
                    }
                }))
        };
        h_flex()
            .mt(px(30.))
            .gap(px(4.))
            .border_b_1()
            .border_color(p.border)
            .child(tab(Tab::Summary, "Resumen", None, cx))
            .child(tab(Tab::History, "Historial", Some(count), cx))
            .child(tab(Tab::Progress, "Progreso", None, cx))
            .when(!crate::val::tft(), |d| d.child(tab(Tab::Champions, "Campeones", None, cx)))
    }

    fn summary(&self, a: &Account, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let vault = self.vault.read(cx);
        let session = vault.store.session();
        let matches: Vec<Match> = session.and_then(|s| s.history.get(&a.id)).cloned().unwrap_or_default();
        let lp = session.and_then(|s| s.lp.get(&a.id)).cloned().unwrap_or_default();
        let game = vault.game.clone();
        let tft = crate::val::tft();
        // Grilla de columnas iguales (CSS: repeat(auto-fill, minmax(230px, 1fr)), máx. 780 px).
        let avail = self.detail_w.min(780.);
        let cols = ((avail + 10.) / 240.).floor().max(1.);

        let strip = |mode: &'static str, label: &'static str, cx: &mut Context<Self>| {
            let list: Vec<&Match> = matches.iter().filter(|m| m.mode == mode).take(10).collect();
            (!list.is_empty()).then(|| {
                h_flex()
                    .gap(px(12.))
                    .mt(px(18.))
                    .flex_wrap()
                    .child(caps(label, &p))
                    .child(h_flex().gap(px(5.)).children(list.into_iter().map(|m| mini_match(m, &game, &p))))
                    .child(
                        div()
                            .id(SharedString::from(format!("see-{mode}")))
                            .cursor_pointer()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.cyan)
                            .hover(|s| s.underline())
                            .child("Ver historial")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.tab = Tab::History;
                                this.history_mode = mode;
                                cx.notify();
                            })),
                    )
            })
        };

        let cred = |id: &'static str, label: &'static str, value: String, secret: bool, cx: &mut Context<Self>| {
            let shown = if value.is_empty() {
                div().text_size(px(12.)).text_color(p.muted).child("Sin guardar")
            } else if secret {
                div().text_size(px(13.)).text_color(p.text).child(spaced("••••••••"))
            } else {
                div().text_size(px(13.)).text_color(p.text).truncate().child(value.clone())
            };
            div()
                .id(id)
                .relative()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .pl(px(12.))
                .pr(px(38.))
                .py(px(9.))
                .rounded(px(10.))
                .bg(alpha(p.surface, 0.74))
                .border_1()
                .border_color(p.border)
                .cursor_pointer()
                .hover(|s| s.border_color(alpha(p.gold, 0.45)).bg(p.bg))
                .child(caps(label, &p))
                .child(shown)
                .child(div().absolute().right(px(10.)).top_0().bottom_0().flex().items_center().child(Icon::new(IconName::Copy).small().text_color(p.muted)))
                .on_click(cx.listener(move |_, _, window, cx| {
                    if value.is_empty() {
                        return;
                    }
                    ui::copy_secret(value.clone(), cx);
                    window.push_notification(Notification::success(format!("{label} copiado (se borra en 30 s)")), cx);
                }))
        };

        v_flex()
            .pt(px(16.))
            .pb(px(12.))
            .pr(px(6.))
            .child(
                // Grilla de columnas iguales: cada tarjeta toma su columna, así no salta de línea por
                // unos píxeles al cambiar el ancho de la ventana.
                div()
                    .grid()
                    .grid_cols(cols as u16)
                    .max_w(px(780.))
                    .gap(px(10.))
                    // LoL: Solo/Dúo y Flex. TFT: TFT y Double Up.
                    .when(!tft, |d| {
                        d.child(rank_card("Solo/Dúo", a.ranks.solo.as_ref(), lp.get("solo"), &p))
                            .child(rank_card("Flex", a.ranks.flex.as_ref(), lp.get("flex"), &p))
                    })
                    .when(tft, |d| {
                        d.child(rank_card("TFT", a.ranks.tft.as_ref(), lp.get("tft"), &p))
                            .child(rank_card("Double Up", a.ranks.double_up.as_ref(), None, &p))
                    }),
            )
            .children(if tft { strip("tft", "Últimas de TFT", cx) } else { strip("lol", "Últimas de LoL", cx) })
            .child(
                h_flex()
                    .gap(px(18.))
                    .mt(px(16.))
                    .text_size(px(12.5))
                    .text_color(p.text_2)
                    .child(h_flex().gap(px(6.)).child(Icon::empty().path(assets::icon("gamepad-2")).size(px(14.)).text_color(p.cyan)).child(match &a.last_played_at {
                        Some(t) => format!("Jugó {}", ui::ago(Some(t))),
                        None => "Sin partidas registradas".into(),
                    }))
                    .child(h_flex().gap(px(6.)).child(Icon::new(IconName::RefreshCw).size(px(14.)).text_color(p.cyan)).child(match &a.last_synced_at {
                        Some(t) => format!("Datos de {}", ui::ago(Some(t))),
                        None => "Datos sin actualizar".into(),
                    })),
            )
            .child(
                h_flex()
                    .max_w(px(560.))
                    .gap(px(10.))
                    .mt(px(16.))
                    .child(cred("copy-user", "Usuario", a.username.clone(), false, cx))
                    .child(cred("copy-pass", "Contraseña", a.password.clone(), true, cx)),
            )
            .when(!a.notes.is_empty(), |d| d.child(div().max_w(px(560.)).mt(px(12.)).text_size(px(12.5)).text_color(p.text_2).child(a.notes.clone())))
    }

    fn play_button(&self, can_play: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let hovered = self.play_hover;
        let (top, bottom, text_color, glow) = if can_play {
            (p.gold_hi, p.gold, p.on_accent, alpha(p.gold, if hovered { 0.38 } else { 0.28 }))
        } else {
            let cyan: Rgba = p.cyan.into();
            let mix = |t: f32, c: f32| Hsla::from(Rgba { r: cyan.r * t + c * (1. - t), g: cyan.g * t + c * (1. - t), b: cyan.b * t + c * (1. - t), a: 1. });
            (mix(0.88, 1.), mix(0.82, 0.), p.on_cyan, alpha(p.cyan, 0.22))
        };
        let (top, bottom) = if hovered { (ui::lighten(top, 0.06), ui::lighten(bottom, 0.06)) } else { (top, bottom) };
        let label = if can_play { "JUGAR" } else { "INICIAR SESIÓN" };
        let game = sv_core::switcher::Game::from_product(&self.vault.read(cx).store.config.play_game);
        let width = if can_play { 250. } else { 290. };
        div()
            .id("play")
            .relative()
            .w(px(width))
            .h(px(58.))
            .flex_none()
            .mt(px(if hovered { -2. } else { 0. }))
            .cursor_pointer()
            // Mientras se cambia de cuenta, el botón se apaga un poco (como .play-big.loading).
            .when(self.switching, |d| d.opacity(0.65).cursor_default())
            .child(div().absolute().top(px(4.)).bottom(px(4.)).left(px(10.)).right(px(10.)).rounded(px(9.)).shadow(vec![BoxShadow { inset: false,
                color: glow,
                offset: point(px(0.), px(10.)),
                blur_radius: px(if hovered { 40. } else { 34. }),
                spread_radius: px(0.),
            }]))
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, _, window, _| {
                        if let Some(path) = skewed_path(b.origin, f32::from(b.size.width), f32::from(b.size.height), 9.) {
                            window.paint_path(path, linear_gradient(180., linear_color_stop(top, 0.), linear_color_stop(bottom, 1.)));
                        }
                        // Brillo fino arriba (inset 0 1px 0 rgba(255,255,255,.4)).
                        let k = 0.194_380_3 * f32::from(b.size.height) / 2.;
                        window.paint_quad(fill(Bounds::new(point(b.origin.x + px(k + 8.), b.origin.y + px(1.)), size(b.size.width - px(16.), px(1.))), hsla(0., 0., 1., 0.4)));
                        if can_play {
                            let s = 19.;
                            let x = f32::from(b.size.width) / 2. - 58.;
                            if let Some(path) = play_triangle(point(b.origin.x + px(x), b.origin.y + (b.size.height - px(s)) / 2.), s) {
                                window.paint_path(path, text_color);
                            }
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                h_flex()
                    .absolute()
                    .inset_0()
                    .justify_center()
                    .gap(px(12.))
                    .when(can_play, |d| d.pl(px(30.)))
                    .when(!can_play, |d| d.child(Icon::empty().path(assets::icon("log-in")).size(px(20.)).text_color(text_color)))
                    .child(
                        v_flex()
                            .items_center()
                            .child(div().text_size(px(21.)).font_weight(FontWeight::EXTRA_BOLD).text_color(text_color).child(spaced(label)))
                            .when(can_play, |d| {
                                d.child(div().mt(px(-3.)).text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(alpha(text_color, 0.75)).child(game.name().to_uppercase()))
                            }),
                    ),
            )
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.play_hover = *hovered;
                cx.notify();
            }))
            .on_click(cx.listener(|this, _, window, cx| this.play_selected(window, cx)))
    }

    /// Cuadrado con una flecha al lado de Jugar: abre (a la derecha) la lista de juegos.
    fn game_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let open = self.game_menu;
        let (bg, fg) = if open { (alpha(p.gold, 0.45), p.gold_hi) } else { (alpha(p.gold, 0.22), p.gold_hi) };
        div()
            .id("game-menu")
            .relative()
            .w(px(58.))
            .h(px(58.))
            .flex_none()
            .cursor_pointer()
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, _, window, _| {
                        if let Some(path) = skewed_path(b.origin, f32::from(b.size.width), f32::from(b.size.height), 9.) {
                            window.paint_path(path, bg);
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Icon::new(if open { IconName::ChevronRight } else { IconName::ChevronDown }).size(px(20.)).text_color(fg)),
            )
            .tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new("Elegir juego").build(window, cx))
            .on_click(cx.listener(|this, _, _, cx| {
                this.game_menu = !this.game_menu;
                cx.notify();
            }))
    }

    /// Juegos que puede abrir Jugar, a la derecha del cuadrado de la flecha.
    fn game_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use sv_core::switcher::Game;
        let p = palette(cx);
        let current = Game::from_product(&self.vault.read(cx).store.config.play_game);
        h_flex().gap(px(8.)).children(Game::ALL.into_iter().map(|game| {
            let on = game == current;
            h_flex()
                .id(SharedString::from(format!("game-{}", game.product())))
                .h(px(42.))
                .px(px(16.))
                .gap(px(8.))
                .rounded(px(9.))
                .border_1()
                .border_color(if on { alpha(p.gold, 0.7) } else { p.border_strong })
                .bg(if on { alpha(p.gold, 0.16) } else { alpha(p.surface, 0.8) })
                .cursor_pointer()
                .hover(|s| s.border_color(alpha(p.gold, 0.5)))
                .when(on, |d| d.child(Icon::new(IconName::Check).size(px(14.)).text_color(p.gold_hi)))
                .child(div().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).text_color(if on { p.gold_hi } else { p.text }).child(game.short()))
                .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(game.name()).build(window, cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.vault.update(cx, |v, cx| {
                        v.store.config.play_game = game.product().to_string();
                        let _ = v.store.save_config();
                        cx.notify();
                    });
                    this.game_menu = false;
                    cx.notify();
                }))
        }))
    }

    fn actions(&self, a: &Account, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        // Ancho de la ventana bajo el que la fila no cabe entera.
        let width = f32::from(window.viewport_size().width);
        let compact = width < 1180.;
        let tight = width < 1000.;
        let can_play = !a.username.is_empty() && !a.password.is_empty();
        let vault = self.vault.read(cx);
        let (_, caption) = ui::splash_for(a, vault.store.session().map(|s| &s.history), |c| vault.game.champion(c));
        let subtle = |id: &'static str, icon: Icon, label: &'static str| {
            Button::new(id)
                .icon(icon.size(px(16.)))
                .when(!tight, |b| b.label(label))
                .when(tight, |b| b.tooltip(label).w(px(44.)))
                .flex_shrink_0()
                .h(px(42.))
                .px(px(14.))
                .text_size(px(13.5))
                .bg(alpha(p.surface, 0.7))
                .border_color(p.border_strong)
                .text_color(p.text)
        };
        let (vault_edit, acc, acc_id) = (self.vault.clone(), a.clone(), a.id.clone());
        h_flex()
            .gap(px(10.))
            .pt(px(16.))
            .pb(px(24.))
            .child(self.play_button(can_play, cx))
            .when(can_play, |d| d.child(self.game_button(cx)))
            // Con la lista de juegos abierta, ocupa el lugar de Editar y Actualizar.
            .when(self.game_menu && can_play, |d| d.child(self.game_list(cx)))
            .when(!(self.game_menu && can_play), |d| {
                d.child(
                    subtle("edit", Icon::empty().path(assets::icon("pencil")), "Editar")
                        .on_click(move |_, window, cx| crate::dialogs::open_account(vault_edit.clone(), Some(acc.clone()), window, cx)),
                )
                .child(
                    subtle("refresh", Icon::new(IconName::RefreshCw), "Actualizar")
                        .when(!tight && !crate::val::active(), |b| b.tooltip("Lee rangos, historial y maestrías desde el cliente de LoL (esta cuenta tiene que estar abierta ahí)"))
                        .when(!tight && crate::val::active(), |b| b.tooltip("Lee el rango de VALORANT de esta cuenta (necesita el Riot Client con sesión iniciada)"))
                        .loading(self.detecting || (crate::val::active() && self.vault.read(cx).riot_busy))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if crate::val::active() {
                                crate::val::refresh(this.vault.clone(), Some(vec![acc_id.clone()]), window, cx);
                            } else {
                                this.detect(true, Some(acc_id.clone()), window, cx)
                            }
                        })),
                )
                .child(div().flex_1())
                .when(!compact && !crate::val::active(), |d| d.child(div().flex_shrink(1.).min_w_0().truncate().text_size(px(11.5)).text_color(p.muted).child(caption)))
            })
    }

    /// Resumen del modo Valorant: rango del acto con su RR, victorias, mejor rango, últimas partidas.
    fn valorant_summary(&self, a: &Account, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let Some(v) = crate::val::info(a).cloned() else {
            return v_flex()
                .pt(px(18.))
                .gap(px(6.))
                .child(caps("VALORANT", &p))
                .child(div().text_size(px(13.)).text_color(p.text_2).child(
                    "Todavía no hay datos de VALORANT de esta cuenta. Entra con ella al Riot Client, o aprieta Actualizar si ya la abriste alguna vez en el LoL.",
                ))
                // Por qué la lectura automática no guardó nada (si falló).
                .when_some(crate::val::last_status(), |d, s| d.child(div().text_size(px(12.5)).text_color(p.gold_hi).child(format!("Última lectura: {s}"))));
        };
        let color = crate::val::tier_color(v.tier);
        let pct = (v.rr.clamp(0, 100) as f32) / 100.;
        let winrate = if v.games > 0 { (v.wins * 100) / v.games } else { 0 };
        let stats = if v.games > 0 { format!("{}V / {}P · {winrate}% victorias", v.wins, v.games) } else { "Sin partidas competitivas en este acto".to_string() };
        let rank = h_flex()
            .gap(px(14.))
            .px(px(14.))
            .py(px(12.))
            .rounded(px(12.))
            .bg(alpha(p.surface, 0.74))
            .border_1()
            .border_color(p.border_strong)
            .when_some(crate::val::tier_icon(v.tier), |d, icon| d.child(img(icon).size(px(64.)).flex_none().object_fit(ObjectFit::Contain)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.))
                    .child(caps("COMPETITIVO", &p))
                    .child(
                        h_flex()
                            .items_baseline()
                            .gap(px(8.))
                            .child(div().text_size(px(21.)).font_weight(FontWeight::BOLD).text_color(color).child(crate::val::tier_name(v.tier)))
                            .when(v.tier > 0, |d| d.child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.text_2).child(format!("{} RR", v.rr))))
                            .when_some(v.last_rr, |d, rr| {
                                let up = rr >= 0;
                                d.child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(if up { p.ok } else { p.loss }).child(format!("{} {}{} RR", if up { "▲" } else { "▼" }, if up { "+" } else { "−" }, rr.abs())))
                            }),
                    )
                    .child(div().text_size(px(12.)).text_color(p.muted).child(stats))
                    .when(v.tier > 0, |d| {
                        d.child(div().mt(px(4.)).h(px(4.)).w(px(260.)).rounded(px(4.)).bg(p.surface_3).child(div().h_full().w(relative(pct)).rounded(px(4.)).bg(color)))
                    })
                    .when(v.leaderboard_rank > 0, |d| d.child(div().text_size(px(12.)).text_color(p.text_2).child(format!("#{} en el ranking", v.leaderboard_rank)))),
            )
            .when(v.peak_tier > 0, |d| {
                d.child(
                    v_flex()
                        .items_center()
                        .gap(px(4.))
                        .child(caps("MEJOR RANGO", &p))
                        .when_some(crate::val::tier_icon(v.peak_tier), |d, icon| d.child(img(icon).size(px(40.)).object_fit(ObjectFit::Contain)))
                        .child(div().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(crate::val::tier_color(v.peak_tier)).child(crate::val::tier_name(v.peak_tier))),
                )
            });
        let matches = (!v.matches.is_empty()).then(|| {
            h_flex()
                .gap(px(12.))
                .mt(px(18.))
                .flex_wrap()
                .child(caps("ÚLTIMAS DE VALORANT", &p))
                .child(h_flex().gap(px(5.)).children(v.matches.iter().take(10).map(|m| {
                    let up = m.rr_earned >= 0;
                    let c = if up { p.ok } else { p.loss };
                    div()
                        .w(px(46.))
                        .h(px(28.))
                        .rounded(px(6.))
                        .bg(alpha(c, 0.12))
                        .border_1()
                        .border_color(alpha(c, 0.45))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(c)
                        .child(format!("{}{}", if up { "+" } else { "−" }, m.rr_earned.abs()))
                })))
        });
        let footer = [
            v.level.map(|l| format!("Nivel {l}")),
            (!v.game_name.is_empty()).then(|| format!("{}#{}", v.game_name, v.tag_line)),
            v.updated_at.as_deref().map(|t| format!("Datos de {}", ui::ago(Some(t)))),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
        v_flex()
            .pt(px(16.))
            .pb(px(12.))
            .pr(px(6.))
            .child(div().max_w(px(780.)).child(rank))
            .children(matches)
            .child(div().mt(px(14.)).text_size(px(12.5)).text_color(p.text_2).child(footer))
    }

    pub(crate) fn detail(&mut self, a: &Account, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Partidas del juego elegido (LoL o TFT).
        let mode = if crate::val::tft() { "tft" } else { "lol" };
        let count = self.vault.read(cx).store.session().and_then(|s| s.history.get(&a.id)).map(|m| m.iter().filter(|x| (x.mode == "tft") == (mode == "tft")).count()).unwrap_or(0);
        let val = crate::val::active();
        let body = match self.tab {
            _ if val => self.valorant_summary(a, cx).into_any_element(),
            // Campeones es del LoL: en el TFT se muestra el resumen.
            Tab::Champions if crate::val::tft() => self.summary(a, cx).into_any_element(),
            Tab::Summary => self.summary(a, cx).into_any_element(),
            Tab::History => self.history_tab(a, cx),
            Tab::Progress => self.progress_tab(a, cx),
            Tab::Champions => self.champions_tab(a, cx),
        };
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .pt(px(30.))
            .pl(px(22.))
            .pr(px(36.))
            .child(self.hero(a, cx))
            // Historial, progreso y campeones son del LoL.
            .when(!val, |d| d.child(self.tabs(a, count, cx)))
            .child(div().id("detail-body").flex_1().min_h_0().overflow_y_scroll().child(body))
            .child(self.actions(a, window, cx))
    }
}
