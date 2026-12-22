use super::*;
use gpui::WindowControlArea as Area;

fn row() -> Div {
    div().flex().items_center()
}
fn col() -> Div {
    div().flex().flex_col()
}
fn center() -> Div {
    row().justify_center()
}
/// Everything that appears fades in. Short and calm, no movement.
fn fade<E: IntoElement + Styled + 'static>(id: &'static str, element: E) -> AnimationElement<E> {
    element.with_animation(
        id,
        Animation::new(std::time::Duration::from_millis(FADE_MS)).with_easing(ease_out_quint()),
        |e, delta| e.opacity(delta),
    )
}
fn title(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(TITLE))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}
fn label(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(LABEL))
        .text_color(rgb(pal().soft))
        .child(text.into())
}
fn button(id: impl Into<ElementId>) -> Stateful<Div> {
    center()
        .id(id)
        .gap(px(XXS))
        .h(px(BUTTON))
        .px(px(XS))
        .rounded(px(RAD))
        .flex_none()
        .cursor_pointer()
        .text_size(px(LABEL))
        .text_color(rgb(pal().light))
        .hover(|s| s.bg(rgb(pal().hover)))
        .active(|s| s.opacity(0.75))
}
fn square(id: impl Into<ElementId>) -> Stateful<Div> {
    button(id).size(px(BUTTON)).px_0()
}
fn loading_spinner() -> impl IntoElement {
    icon(Glyph::Spinner, TITLE, pal().accent).with_animation(
        "loading-spinner",
        Animation::new(Duration::from_millis(SPIN_MS)).repeat(),
        |svg, phase| svg.with_transformation(Transformation::rotate(radians(phase * std::f32::consts::TAU))),
    )
}

fn playback_fill(progress: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            // Clip the full rounded tile so the moving edge stays straight.
            let mut visible = bounds;
            visible.size.width *= progress;
            window.with_content_mask(Some(ContentMask { bounds: visible }), |window| {
                window.paint_quad(fill(bounds, rgb(pal().active)).corner_radii(px(RAD)));
            });
        },
    )
    .absolute()
    .inset_0()
}

fn sound_rows<T>(
    items: &[T], columns: usize, mut cell: impl FnMut(usize, &T) -> Stateful<Div>,
) -> Vec<Div> {
    let columns = columns.max(1);
    items.chunks(columns).enumerate().map(|(i, chunk)| {
        let mut line = row().gap(px(XXS)).flex_none();
        // Same box for every cell and gap, so padding inside a cell never changes its width.
        for (j, item) in chunk.iter().enumerate() {
            line = line.child(div().flex().flex_1().min_w_0().child(cell(i * columns + j, item)));
        }
        for _ in chunk.len()..columns {
            line = line.child(div().flex_1().min_w_0());
        }
        line
    }).collect()
}

fn strip(w: &mut Window, x: f32, y: f32, width: f32, height: f32, radius: f32, color: u32) {
    w.paint_quad(
        fill(
            Bounds::new(point(px(x), px(y)), size(px(width), px(height))),
            rgb(color),
        )
        .corner_radii(px(radius)),
    );
}
/// Output level from the bottom up, in round segments like the bars of the app icon.
fn level_meter(level: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let p = pal();
            let width = f32::from(bounds.size.width);
            let step = f32::from(bounds.size.height) / 18.;
            let bottom = f32::from(bounds.origin.y) + f32::from(bounds.size.height);
            for i in 0..18 {
                let color = if (i as f32) >= level * 18. {
                    p.tile
                } else if i >= 16 {
                    p.hot
                } else if i >= 13 {
                    p.warn
                } else {
                    p.accent
                };
                let height = step - 2.;
                strip(w, f32::from(bounds.origin.x), bottom - (i + 1) as f32 * step + 1., width, height,
                    width.min(height) / 2., color);
            }
        },
    )
    .w(px(XXS))
    .h_full()
}
fn meter(level: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let p = pal();
            let step = f32::from(bounds.size.width) / 18.;
            for i in 0..18 {
                let color = if (i as f32) >= level * 18. {
                    p.track
                } else if i >= 16 {
                    p.hot
                } else if i >= 13 {
                    p.warn
                } else {
                    p.accent
                };
                strip(w, f32::from(bounds.origin.x) + i as f32 * step, f32::from(bounds.origin.y),
                    step - 1.6, SM, step / 2., color);
            }
        },
    )
    .h(px(SM))
    .flex_1()
}
fn switch(on: bool) -> Div {
    row()
        .flex_none()
        .w(px(SWITCH))
        .h(px(MD))
        .px(px(2.))
        .rounded_full()
        .bg(rgb(if on { pal().accent } else { pal().track }))
        .when(on, |s| s.justify_end())
        .child(
            div()
                .size(px(SM))
                .rounded_full()
                .bg(rgb(if on { pal().ink } else { pal().text })),
        )
}
fn toggle(id: &'static str, on: bool) -> Stateful<Div> {
    row().id(id).h(px(ROW)).cursor_pointer().child(switch(on))
}

impl Studio {
    fn bar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let tabs = row()
            .gap(px(2.))
            .child(self.tab(Tab::Board, Glyph::Board, "Soundboard", cx))
            .child(self.tab(Tab::Market, Glyph::Market, t("Marktplatz", "Market"), cx));
        let panel_button = |id: &'static str, glyph, panel| {
            let selected = self.panel == Some(panel);
            center()
                .id(id)
                .w(px(CAPTION_BUTTON))
                .h_full()
                .cursor_pointer()
                .when(selected, |v| v.bg(rgb(pal().tile)))
                .hover(|v| v.bg(rgb(pal().hover)))
                .child(icon(glyph, MD, if selected { pal().text } else { pal().light }))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.menu = None;
                    s.editor = None;
                    s.message = None;
                    s.close_panel();
                    s.panel = (!selected).then_some(panel);
                    cx.notify();
                }))
        };
        let control = |glyph, area, close| {
            center()
                .w(px(CAPTION_BUTTON))
                .h_full()
                .window_control_area(area)
                .hover(move |v| v.bg(rgb(if close { pal().close_hover } else { pal().hover })))
                .child(icon(glyph, TITLE, pal().light))
        };
        row()
            .h(px(HEADER))
            .flex_none()
            .child(
                row()
                    .h_full()
                    .pl(px(SM))
                    .pr(px(MD))
                    .gap(px(XS))
                    .window_control_area(Area::Drag)
                    .child(app_icon(MD + 2.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Fono")),
            )
            .child(tabs)
            .child(div().flex_1().min_w_0().h_full().window_control_area(Area::Drag))
            .child(panel_button("help", Glyph::Help, Panel::Help))
            .child(panel_button("info", Glyph::Info, Panel::Info))
            .child(
                center()
                    .id("theme")
                    .w(px(CAPTION_BUTTON))
                    .h_full()
                    .cursor_pointer()
                    .hover(|v| v.bg(rgb(pal().hover)))
                    .child(icon(if is_light() { Glyph::Moon } else { Glyph::Sun }, MD, pal().light))
                    .on_click(cx.listener(|s, _, _, cx| s.set_light(!is_light(), cx))),
            )
            .child(
                center()
                    .id("language")
                    .w(px(CAPTION_BUTTON))
                    .h_full()
                    .cursor_pointer()
                    .hover(|v| v.bg(rgb(pal().hover)))
                    .text_size(px(TINY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(pal().soft))
                    .child(if crate::lang::english() { "EN" } else { "DE" })
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.set_english(!crate::lang::english(), cx);
                    })),
            )
            .child(control(Glyph::Min, Area::Min, false))
            .child(control(
                if window.is_maximized() {
                    Glyph::Restore
                } else {
                    Glyph::Max
                },
                Area::Max,
                false,
            ))
            .child(control(Glyph::Close, Area::Close, true))
    }

    fn slider(&self, gain: Gain, cx: &mut Context<Self>) -> Div {
        let (fraction, text) = self.level(gain);
        let bounds = Rc::new(Cell::new((0., 1.)));
        let layout = bounds.clone();
        let track = canvas(
            move |rect, _, _| {
                let start = f32::from(rect.origin.x) + 5.;
                let width = (f32::from(rect.size.width) - 10.).max(1.);
                layout.set((start, width));
                (start, width)
            },
            move |rect, (x, width), w, _| {
                let y = f32::from(rect.origin.y) + SM;
                strip(w, x, y - TRACK_HEIGHT / 2., width, TRACK_HEIGHT, TRACK_HEIGHT / 2., pal().track);
                if fraction > 0. {
                    strip(w, x, y - TRACK_HEIGHT / 2., fraction * width, TRACK_HEIGHT, TRACK_HEIGHT / 2., pal().light);
                }
                let r = SLIDER_KNOB / 2.;
                strip(w, x + fraction * width - r, y - r, SLIDER_KNOB, SLIDER_KNOB, r, pal().text);
            },
        )
        .size_full();
        row()
            .gap(px(SMALL))
            .h(px(LG))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .cursor_pointer()
                    .child(track)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                            let (start, width) = bounds.get();
                            s.drag = Some(Drag { gain, axis: Axis::Across, start, width });
                            s.adjust(e.position, cx);
                            cx.stop_propagation();
                        }),
                    ),
            )
            .child(
                label(text)
                    .w(px(PERCENT))
                    .text_right()
                    .text_color(rgb(pal().light)),
            )
    }

    fn select(&self, which: Choice, text: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let id = match which {
            Choice::Mic => "mic",
            Choice::Phones => "phones",
            Choice::Cable => "cable",
        };
        row()
            .id(id)
            .flex_1()
            .min_w_0()
            .justify_between()
            .gap(px(SMALL))
            .h(px(ROW))
            .px(px(XS))
            .bg(rgb(pal().tile))
            .rounded(px(RAD))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(pal().hover)))
            .child(div().truncate().child(text.to_owned()))
            .child(icon(Glyph::Down, TITLE, pal().soft))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.stop_test();
                s.menu = Some(which);
                s.message = None;
                cx.notify();
            }))
    }

    /// Level of a control as a fraction of its range, and the text shown next to it.
    fn level(&self, gain: Gain) -> (f32, String) {
        let voice = &self.settings.voice;
        let (level, max) = match gain {
            Gain::Mic => (self.settings.mic_gain, crate::bus::MAX_GAIN),
            Gain::Monitor => (self.settings.monitor_gain, 100),
            Gain::Board => (self.settings.clip_gain, 100),
            Gain::Denoise => (voice.denoise_level, 100),
            Gain::Gate => (voice.gate_level, crate::voice::GATE_RANGE),
            Gain::Compress => (voice.compress_level, 100),
            Gain::Pitch => ((voice.pitch - crate::voice::PITCH_MIN) as u32,
                (crate::voice::PITCH_MAX - crate::voice::PITCH_MIN) as u32),
            Gain::Echo => (voice.echo_level, 100),
            Gain::Clip(id) => (self.pads.iter().find(|pad| pad.id == id)
                .and_then(|pad| self.settings.clip_volumes.get(&pad.identity()).copied())
                .unwrap_or(100), 100),
            Gain::EchoDuration => (voice.echo_duration, 100),
        };
        let text = match gain {
            Gain::Gate => format!("{} dB", crate::voice::gate_db(level)),
            Gain::Pitch => format!("{} st", voice.pitch),
            _ => format!("{level} %"),
        };
        (level as f32 / max as f32, text)
    }

    /// A vertical fader of the desk. Drag up for more.
    fn fader(&self, gain: Gain, cx: &mut Context<Self>) -> Div {
        let (fraction, _) = self.level(gain);
        let bounds = Rc::new(Cell::new((0., 1.)));
        let layout = bounds.clone();
        let (cap_width, cap_height) = FADER_CAP;
        let track = canvas(
            move |rect, _, _| {
                let top = f32::from(rect.origin.y) + cap_height / 2.;
                let height = (f32::from(rect.size.height) - cap_height).max(1.);
                layout.set((top, height));
                (top, height)
            },
            move |rect, (top, height), w, _| {
                let p = pal();
                let x = f32::from(rect.origin.x) + f32::from(rect.size.width) / 2.;
                let half = FADER_WIDTH / 2.;
                strip(w, x - half, top, FADER_WIDTH, height, half, p.track);
                let y = top + (1. - fraction) * height;
                if fraction > 0. {
                    strip(w, x - half, y, FADER_WIDTH, top + height - y, half, p.light);
                }
                strip(w, x - cap_width / 2., y - cap_height / 2., cap_width, cap_height, cap_height / 2., p.text);
            },
        )
        .size_full();
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .cursor_pointer()
            .child(track)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    let (start, width) = bounds.get();
                    s.drag = Some(Drag { gain, axis: Axis::Up, start, width });
                    s.adjust(e.position, cx);
                    cx.stop_propagation();
                }),
            )
    }

    /// Small device picker at the top of a channel strip.
    fn device(&self, which: Choice, text: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let id = match which {
            Choice::Mic => "strip-mic",
            Choice::Phones => "strip-phones",
            Choice::Cable => "strip-cable",
        };
        center()
            .id(id)
            .w_full()
            .h(px(BUTTON))
            .px(px(XXS))
            .rounded(px(RAD_SM))
            .bg(rgb(pal().tile))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(pal().hover)))
            .text_size(px(TINY))
            .text_color(rgb(pal().soft))
            .child(div().min_w_0().truncate().child(text.to_owned()))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.stop_test();
                s.menu = Some(which);
                s.message = None;
                cx.notify();
            }))
    }

    fn channel(
        &self,
        strip: Strip,
        glyph: Glyph,
        name: &'static str,
        picker: impl IntoElement,
        gain: Gain,
        foot: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> Div {
        let (_, text) = self.level(gain);
        col()
            .on_mouse_down(MouseButton::Right, cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                s.open_popup(e.position, Target::Strip(strip), cx);
            }))
            .w(px(STRIP))
            .flex_none()
            .h_full()
            .items_center()
            .gap(px(XS))
            .child(
                center()
                    .h(px(LG))
                    .gap(px(SMALL))
                    .child(icon(glyph, TITLE, pal().light))
                    .child(
                        div()
                            .text_size(px(LABEL))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(pal().light))
                            .child(name),
                    ),
            )
            .child(picker)
            .child(self.fader(gain, cx))
            .child(
                div()
                    .font_family(MONO)
                    .text_size(px(TINY))
                    .text_color(rgb(pal().soft))
                    .child(text),
            )
            .child(foot)
    }

    /// The left side: one strip each for voice, clips and monitor, then the output.
    fn desk(&self, cx: &mut Context<Self>) -> Div {
        let foot = |id: &'static str, glyph, on: bool| {
            center()
                .id(id)
                .w_full()
                .h(px(ROW))
                .flex_none()
                .rounded(px(RAD_SM))
                .cursor_pointer()
                .bg(rgb(if on { pal().hover } else { pal().tile }))
                .hover(|v| v.bg(rgb(pal().hover)))
                .active(|v| v.opacity(0.75))
                .child(icon(glyph, MD, if on { pal().text } else { pal().soft }))
        };
        let mic = self.devices.mics.iter().find(|d| d.id == self.settings.mic);
        let phones = self.devices.phones.iter().find(|d| d.id == self.settings.phones);
        let divider = div().w(px(1.)).h_full().flex_none().bg(rgb(pal().boundary));
        row()
            .flex_none()
            .h_full()
            .gap(px(XS))
            .p(px(XS))
            .rounded(px(RAD))
            .bg(rgb(pal().field))
            .child(self.channel(
                Strip::Mic,
                if self.muted { Glyph::Mute } else { Glyph::Mic },
                t("Mikro", "Mic"),
                self.device(Choice::Mic, mic.map(|d| d.short()).unwrap_or(t("Auswählen", "Choose")), cx),
                Gain::Mic,
                foot("mute", if self.muted { Glyph::Mute } else { Glyph::Mic }, !self.muted)
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.set_mute(!s.muted);
                        cx.notify();
                    })),
                cx,
            ))
            .child(self.channel(
                Strip::Clips,
                Glyph::Board,
                "Clips",
                center()
                    .id("playback-settings")
                    .w_full()
                    .h(px(BUTTON))
                    .rounded(px(RAD_SM))
                    .bg(rgb(pal().tile))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(pal().hover)))
                    .text_size(px(TINY))
                    .text_color(rgb(pal().soft))
                    .child(t("Abspielen", "Playback"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.panel = Some(Panel::Playback);
                        cx.notify();
                    })),
                Gain::Board,
                foot("stop", Glyph::Stop, false).on_click(cx.listener(|s, _, _, cx| {
                    s.stop_clips();
                    cx.notify();
                })),
                cx,
            ))
            .child(self.channel(
                Strip::Monitor,
                Glyph::Headphones,
                t("Mithören", "Monitor"),
                self.device(Choice::Phones, phones.map(|d| d.short()).unwrap_or(t("Auswählen", "Choose")), cx),
                Gain::Monitor,
                foot("monitor", Glyph::Headphones, self.monitor || self.waiting.monitor).on_click(cx.listener(|s, _, _, cx| {
                    s.set_monitor(!s.monitor && !s.waiting.monitor, cx);
                    cx.notify();
                })),
                cx,
            ))
            .child(divider)
            .child(self.master(cx))
    }

    /// Output picker, level, the main button and what is going on.
    fn master(&self, cx: &mut Context<Self>) -> Div {
        let mic = self.devices.mics.iter().find(|d| d.id == self.settings.mic);
        let route = self.devices.route(&self.settings);
        let live = self.live();
        let setup = self.settings.direct && self.setup_needed && !live;
        let waiting_mix = self.waiting.mix;
        let status = match &self.engine {
            Some(engine) if engine.connecting() => t("Prüfe Mikrofon …", "Checking microphone …"),
            Some(engine) if engine.is_live() => {
                if self.settings.direct {
                    t("Live · Direkt", "Live · Direct")
                } else if self.auto.active() {
                    "Live · Discord"
                } else {
                    "Live"
                }
            }
            _ if waiting_mix => t("Warte auf Gerät", "Waiting for device"),
            Some(engine) if engine.previewing_clip() => t("Vorhören", "Preview"),
            Some(_) => t("Nur Kopfhörer", "Headphones only"),
            None => t("Aus", "Off"),
        };
        let waiting = !self.settings.direct && self.settings.auto_discord && self.engine.is_none();
        let mix = center()
            .id("send")
            .w_full()
            .h(px(LG + SM))
            .flex_none()
            .gap(px(XXS))
            .cursor_pointer()
            .rounded(px(RAD))
            .font_weight(FontWeight::SEMIBOLD)
            .bg(rgb(pal().accent))
            .text_color(rgb(pal().ink))
            .hover(|b| b.bg(rgb(pal().accent_hover)))
            .active(|b| b.opacity(0.75))
            .text_size(px(LABEL))
            .child(icon(if live || waiting_mix { Glyph::Stop } else { Glyph::Power }, TITLE, pal().ink))
            .child(if setup {
                if self.setting_up {
                    t("Warte …", "Wait …")
                } else {
                    t("Einrichten", "Set up")
                }
            } else if live || waiting_mix {
                t("Mix stoppen", "Stop mix")
            } else {
                t("Mix starten", "Start mix")
            })
            .on_click(cx.listener(|s, _, _, cx| {
                if s.settings.direct && s.setup_needed && !s.live() {
                    s.setup_direct(cx);
                    return;
                }
                s.set_mix(!s.live() && !s.waiting.mix, cx);
                cx.notify();
            }));
        col()
            .on_mouse_down(MouseButton::Right, cx.listener(|s, e: &MouseDownEvent, _, cx| {
                s.open_popup(e.position, Target::Strip(Strip::Output), cx);
            }))
            .w(px(MASTER))
            .flex_none()
            .h_full()
            .gap(px(XS))
            .child(
                row()
                    .h(px(LG))
                    .gap(px(SMALL))
                    .child(icon(Glyph::Cable, TITLE, pal().light))
                    .child(
                        div()
                            .text_size(px(LABEL))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(pal().light))
                            .child("Discord"),
                    ),
            )
            .child(row().w_full().child(self.select(
                Choice::Cable,
                if self.settings.direct {
                    mic.map(|d| d.short()).unwrap_or(t("Wie Mikrofon", "Same as mic"))
                } else {
                    route.map(|r| r.capture_name()).unwrap_or(t("Kabel fehlt", "Cable missing"))
                },
                cx,
            )))
            .child(center().flex_1().min_h_0().w_full().py(px(XS)).child(level_meter(self.meter)))
            .child(mix)
            .child(
                col()
                    .w_full()
                    .flex_none()
                    .gap(px(2.))
                    .px(px(XS))
                    .py(px(XXS))
                    .rounded(px(RAD_SM))
                    .bg(rgb(pal().tile))
                    .child(
                        row()
                            .gap(px(XXS))
                            .text_size(px(LABEL))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if live { pal().text } else { pal().soft }))
                            .child(
                                div()
                                    .size(px(XXS))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(rgb(if live { pal().accent } else { pal().track })),
                            )
                            .child(div().truncate().child(status)),
                    )
                    .when(waiting, |v| v.child(label(t("Discord-Automatik", "Discord auto")).text_size(px(TINY)))),
            )
    }

    /// One effect of the voice rack: turn it to set the level, click its name to switch it.
    fn knob(
        &self,
        id: &'static str,
        name: &'static str,
        gain: Option<Gain>,
        on: bool,
        flip: fn(&mut crate::routing::Voice),
        cx: &mut Context<Self>,
    ) -> Div {
        let (fraction, text) = match gain {
            Some(gain) => self.level(gain),
            None => (if on { 1. } else { 0. }, if on { t("An", "On") } else { t("Aus", "Off") }.to_owned()),
        };
        let dial = canvas(
            |_, _, _| (),
            move |bounds, _, w, _| {
                let p = pal();
                let side = f32::from(bounds.size.width).min(f32::from(bounds.size.height));
                let (mx, my) = (
                    f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.,
                    f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.,
                );
                let width = 4.;
                let radius = side / 2. - width / 2. - 1.;
                let at = |share: f32, reach: f32| {
                    let angle = (135. + 270. * share).to_radians();
                    point(px(mx + reach * angle.cos()), px(my + reach * angle.sin()))
                };
                let round = |line_width| PathStyle::Stroke(StrokeOptions {
                    line_width,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                });
                let arc = |w: &mut Window, to: f32, color: u32| {
                    let mut path = PathBuilder::stroke(px(width)).with_style(round(width));
                    path.move_to(at(0., radius));
                    // Split the sweep so no single arc spans more than half a turn.
                    let mut done = 0.;
                    while done < to {
                        let next = (done + 0.5).min(to);
                        path.arc_to(point(px(radius), px(radius)), px(0.), false, true, at(next, radius));
                        done = next;
                    }
                    if let Ok(path) = path.build() {
                        w.paint_path(path, rgb(color));
                    }
                };
                arc(w, 1., p.track);
                if fraction > 0.005 {
                    arc(w, fraction, if on { p.accent } else { p.soft });
                }
                let core = radius - width - 2.;
                strip(w, mx - core, my - core, 2. * core, 2. * core, core, p.tile);
                let mut needle = PathBuilder::stroke(px(2.)).with_style(round(2.));
                needle.move_to(at(fraction, core * 0.25));
                needle.line_to(at(fraction, core * 0.7));
                if let Ok(path) = needle.build() {
                    w.paint_path(path, rgb(if on { p.text } else { p.soft }));
                }
            },
        )
        .size(px(KNOB));
        col()
            .on_mouse_down(MouseButton::Right, cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                s.open_popup(e.position, Target::Knob { gain, on, flip }, cx);
            }))
            .w(px(KNOB_COLUMN))
            .flex_none()
            .items_center()
            .gap(px(SMALL))
            .child(
                div()
                    .id(id)
                    .size(px(KNOB))
                    .flex_none()
                    .when(gain.is_some(), |v| v.cursor_pointer())
                    .child(dial)
                    .when_some(gain, |v, gain| {
                        v.on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                                let (from, _) = s.level(gain);
                                s.drag = Some(Drag { gain, axis: Axis::Turn(from), start: e.position.y.into(), width: 160. });
                                cx.stop_propagation();
                            }),
                        )
                    })
                    .when(gain.is_none(), |v| {
                        v.cursor_pointer().on_click(cx.listener(move |s, _, _, cx| s.toggle_effect(flip, cx)))
                    }),
            )
            .child(
                col()
                    .id((id, 1usize))
                    .items_center()
                    .max_w_full()
                    .px(px(SMALL))
                    .rounded(px(RAD_SM))
                    .cursor_pointer()
                    .hover(|v| v.bg(rgb(pal().tile)))
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_size(px(TINY))
                            .text_color(rgb(if on { pal().text } else { pal().soft }))
                            .child(name),
                    )
                    .child(div().whitespace_nowrap().font_family(MONO).text_size(px(TINY)).text_color(rgb(pal().soft)).child(text))
                    .on_click(cx.listener(move |s, _, _, cx| s.toggle_effect(flip, cx))),
            )
    }

    /// Voice effects as a row of knobs below the soundboard.
    fn rack(&self, cx: &mut Context<Self>) -> Div {
        let v = self.settings.voice;
        let preset = |id: &'static str, glyph| square(id).bg(rgb(pal().tile)).child(icon(glyph, TITLE, pal().light));
        row()
            .flex_none()
            .h(px(RACK))
            .gap(px(SMALL))
            .px(px(SM))
            .rounded(px(RAD))
            .bg(rgb(pal().field))
            .child(
                col()
                    .flex_none()
                    .gap(px(SMALL))
                    .mr(px(XS))
                    .child(
                        row()
                            .gap(px(XS))
                            .mb(px(SMALL))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(icon(Glyph::Voice, MD, if v.any() { pal().accent } else { pal().soft }))
                            .child(t("Stimme", "Voice")),
                    )
                    .child(
                        row()
                            .gap(px(SMALL))
                            .child(preset("voice-natural", Glyph::Natural)
                                .on_click(cx.listener(|s, _, _, cx| s.voice_preset(0, false, false, false, cx))))
                            .child(preset("voice-deep", Glyph::Deep)
                                .on_click(cx.listener(|s, _, _, cx| s.voice_preset(-5, true, true, true, cx))))
                            .child(preset("voice-high", Glyph::High)
                                .on_click(cx.listener(|s, _, _, cx| s.voice_preset(5, true, true, true, cx)))),
                    )
                    .child(
                        row()
                            .gap(px(SMALL))
                            .child(preset("voice-robot", Glyph::Robot)
                                .on_click(cx.listener(|s, _, _, cx| s.voice_preset(7, false, false, true, cx))))
                            .child(preset("voice-reset", Glyph::Reload)
                                .on_click(cx.listener(|s, _, _, cx| s.reset_voice_preset(cx)))),
                    ),
            )
            .child(self.knob("fx-denoise", t("Rauschen", "Noise"), Some(Gain::Denoise), v.denoise,
                |v| v.denoise = !v.denoise, cx))
            .child(self.knob("fx-pitch", "Pitch", Some(Gain::Pitch), v.pitch != 0,
                |v| v.pitch = if v.pitch == 0 { 4 } else { 0 }, cx))
            .child(self.knob("fx-gate", "Gate", Some(Gain::Gate), v.gate, |v| v.gate = !v.gate, cx))
            .child(self.knob("fx-echo", t("Hall", "Reverb"), Some(Gain::Echo), v.echo, |v| v.echo = !v.echo, cx))
            .child(self.knob("fx-echo-duration", "Echo", Some(Gain::EchoDuration), v.echo, |v| v.echo = !v.echo, cx))
            .child(self.knob("fx-comp", t("Kompressor", "Compressor"), Some(Gain::Compress), v.compress,
                |v| v.compress = !v.compress, cx))
            .child(self.knob("fx-hp", t("Brummfilter", "Hum filter"), None, v.highpass,
                |v| v.highpass = !v.highpass, cx))
    }

    /// One row of a right-click menu. The menu closes before the action runs.
    fn entry(
        &self,
        id: &'static str,
        glyph: Glyph,
        text: impl Into<SharedString>,
        danger: bool,
        action: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let color = if danger { pal().danger } else { pal().light };
        row()
            .id(id)
            .h(px(ROW + SMALL))
            .px(px(XS))
            .gap(px(XS))
            .rounded(px(RAD_SM))
            .cursor_pointer()
            .text_color(rgb(if danger { pal().danger } else { pal().text }))
            .hover(|v| v.bg(rgb(pal().active)))
            .active(|v| v.opacity(0.75))
            .child(icon(glyph, MD, color))
            .child(div().flex_1().min_w_0().truncate().child(text.into()))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.popup = None;
                action(s, cx);
                cx.notify();
            }))
    }

    fn popup_entries(&self, target: &Target, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let gap = || div().h(px(SMALL)).into_any_element();
        let mut items = Vec::new();
        match target.clone() {
            Target::Pad(id) => {
                let Some(pad) = self.pads.iter().find(|pad| pad.id == id) else { return items };
                let playing = self.engine.as_ref().is_some_and(|e| e.controls.progress(id).is_some());
                let shortcut = self.bindings.get(&id).map(|key| key.label());
                items.push(self.entry("pop-play", if playing { Glyph::Stop } else { Glyph::Play },
                    if playing { t("Stoppen", "Stop") } else { t("Abspielen", "Play") }, false,
                    move |s, cx| s.trigger(id, cx), cx).into_any_element());
                items.push(self.entry("pop-key", Glyph::Keyboard,
                    match shortcut {
                        Some(key) => format!("{} · {key}", t("Kürzel ändern", "Change shortcut")),
                        None => t("Tastenkürzel festlegen", "Set keyboard shortcut").to_string(),
                    }, false,
                    move |s, cx| s.open_clip(id, ClipAction::Record(None), cx), cx).into_any_element());
                items.push(self.entry("pop-volume", Glyph::Speaker, t("Lautstärke …", "Volume …"), false,
                    move |s, cx| s.open_clip(id, ClipAction::Options, cx), cx).into_any_element());
                items.push(self.entry("pop-volume-reset", Glyph::Reload, t("Lautstärke zurücksetzen", "Reset volume"), false,
                    move |s, cx| s.reset_level(Gain::Clip(id), cx), cx).into_any_element());
                items.push(gap());
                items.push(self.entry("pop-remove", Glyph::Remove, t("Vom Soundboard entfernen", "Remove from soundboard"), false,
                    move |s, cx| s.open_clip(id, ClipAction::Remove, cx), cx).into_any_element());
                if pad.deletable() {
                    items.push(self.entry("pop-delete", Glyph::Trash, t("Datei löschen", "Delete file"), true,
                        move |s, cx| s.open_clip(id, ClipAction::Delete, cx), cx).into_any_element());
                }
            }
            Target::Sound(sound) => {
                let playing = self.previewing(&sound.audio);
                let added = on_board(&self.settings, &sound);
                let (play, add) = (sound.clone(), sound);
                items.push(self.entry("pop-preview", if playing { Glyph::Stop } else { Glyph::Headphones },
                    if playing { t("Vorhören stoppen", "Stop preview") } else { t("Vorhören", "Preview") }, false,
                    move |s, cx| s.preview(play.clone(), cx), cx).into_any_element());
                items.push(self.entry("pop-add", if added { Glyph::Check } else { Glyph::Plus },
                    if added { t("Im Soundboard zeigen", "Show on soundboard") } else { t("Zum Soundboard hinzufügen", "Add to soundboard") },
                    false, move |s, cx| s.add_sound(add.clone(), cx), cx).into_any_element());
            }
            Target::Strip(strip) => {
                let choose = |which: Choice| move |s: &mut Self, _: &mut Context<Self>| {
                    s.stop_test();
                    s.menu = Some(which);
                };
                match strip {
                    Strip::Mic => {
                        items.push(self.entry("pop-device", Glyph::Mic, t("Mikrofon wählen", "Choose microphone"), false,
                            choose(Choice::Mic), cx).into_any_element());
                        items.push(self.entry("pop-mute", if self.muted { Glyph::Mic } else { Glyph::Mute },
                            if self.muted { t("Stumm aus", "Unmute") } else { t("Stummschalten", "Mute") }, false,
                            |s, _| s.set_mute(!s.muted), cx).into_any_element());
                        items.push(self.entry("pop-reset", Glyph::Reload, t("Pegel zurücksetzen", "Reset level"), false,
                            |s, cx| s.reset_level(Gain::Mic, cx), cx).into_any_element());
                    }
                    Strip::Clips => {
                        items.push(self.entry("pop-playback", Glyph::Sliders, t("Abspielverhalten", "Playback behavior"), false,
                            |s, _| s.panel = Some(Panel::Playback), cx).into_any_element());
                        items.push(self.entry("pop-stop", Glyph::Stop, t("Alle stoppen", "Stop all"), false,
                            |s, _| s.stop_clips(), cx).into_any_element());
                        items.push(self.entry("pop-reset", Glyph::Reload, t("Pegel zurücksetzen", "Reset level"), false,
                            |s, cx| s.reset_level(Gain::Board, cx), cx).into_any_element());
                    }
                    Strip::Monitor => {
                        items.push(self.entry("pop-device", Glyph::Headphones, t("Kopfhörer wählen", "Choose headphones"), false,
                            choose(Choice::Phones), cx).into_any_element());
                        items.push(self.entry("pop-monitor", Glyph::Headphones,
                            if self.monitor || self.waiting.monitor { t("Mithören aus", "Turn off monitor") } else { t("Mithören an", "Turn on monitor") }, false,
                            |s, cx| s.set_monitor(!s.monitor && !s.waiting.monitor, cx), cx).into_any_element());
                        items.push(self.entry("pop-reset", Glyph::Reload, t("Pegel zurücksetzen", "Reset level"), false,
                            |s, cx| s.reset_level(Gain::Monitor, cx), cx).into_any_element());
                    }
                    Strip::Output => {
                        let live = self.live() || self.waiting.mix;
                        items.push(self.entry("pop-route", Glyph::Cable, t("Weg zu Discord wählen", "Choose route to Discord"), false,
                            choose(Choice::Cable), cx).into_any_element());
                        items.push(self.entry("pop-mix", if live { Glyph::Stop } else { Glyph::Power },
                            if live { t("Mix stoppen", "Stop mix") } else { t("Mix starten", "Start mix") }, false,
                            |s, cx| {
                                if s.settings.direct && s.setup_needed && !s.live() {
                                    s.setup_direct(cx);
                                } else {
                                    s.set_mix(!s.live() && !s.waiting.mix, cx);
                                }
                            }, cx).into_any_element());
                    }
                }
            }
            Target::Knob { gain, on, flip } => {
                items.push(self.entry("pop-effect", Glyph::Power,
                    if on { t("Ausschalten", "Turn off") } else { t("Einschalten", "Turn on") }, false,
                    move |s, cx| s.toggle_effect(flip, cx), cx).into_any_element());
                if let Some(gain) = gain {
                    items.push(self.entry("pop-reset", Glyph::Reload, t("Standardwert", "Default value"), false,
                        move |s, cx| s.reset_level(gain, cx), cx).into_any_element());
                }
            }
        }
        items
    }

    /// The right-click menu, kept inside the window. A click anywhere else closes it.
    fn popup_view(&self, popup: &Popup, window: &Window, cx: &mut Context<Self>) -> Div {
        let items = self.popup_entries(&popup.target, cx);
        let width = 232.;
        let height = items.len() as f32 * (ROW + SMALL + 2.) + 2. * SMALL;
        let view = window.viewport_size();
        let x = f32::from(popup.at.x).min(f32::from(view.width) - width - XS).max(XS);
        let y = f32::from(popup.at.y).min(f32::from(view.height) - height - XS).max(HEADER);
        let close = |s: &mut Self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>| {
            s.popup = None;
            cx.notify();
        };
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("popup-backdrop")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(close))
                    .on_mouse_down(MouseButton::Right, cx.listener(close)),
            )
            .child(
                col()
                    .id("popup")
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(width))
                    .p(px(SMALL))
                    .gap(px(2.))
                    .rounded(px(RAD))
                    .bg(rgb(pal().hover))
                    .occlude()
                    .text_size(px(BODY))
                    .children(items),
            )
    }

    fn layout_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let market = self.tab == Tab::Market;
        let tiles = if market { self.settings.market_tiles } else { self.settings.board_tiles };
        square("layout")
            .child(icon(if tiles { Glyph::List } else { Glyph::Board }, MD, pal().light))
            .on_click(cx.listener(move |s, _, _, cx| {
                if market {
                    s.settings.market_tiles = !tiles;
                } else {
                    s.settings.board_tiles = !tiles;
                }
                s.save();
                cx.notify();
            }))
    }

    fn pad(&self, pad: &Pad, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let id = pad.id;
        let progress = self.engine.as_ref().and_then(|e| e.controls.progress(id));
        let active = progress.is_some();
        let tiles = self.settings.board_tiles;
        let key = center()
            .flex_none()
            .h(px(KEY))
            .min_w(px(KEY))
            .px(px(SMALL))
            .rounded(px(RAD_SM))
            .bg(rgb(if active { pal().accent } else { pal().base }))
            .text_color(rgb(if active { pal().ink } else { pal().light }))
            .font_family(MONO)
            .text_size(px(TINY))
            .map(|v| {
                if self.loading == Some(id) {
                    v.child(loading_spinner())
                } else if index < 9 {
                    v.child((index + 1).to_string())
                } else {
                    v.child(icon(Glyph::File, LABEL, if active { pal().ink } else { pal().light }))
                }
            });
        let options = square(("options", id))
            .rounded(px(RAD_SM))
            .text_color(rgb(pal().soft))
            .child("•••")
            .on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                cx.stop_propagation();
                s.open_popup(e.position(), Target::Pad(id), cx);
            }));
        let shortcut = self.bindings.get(&id).map(|key| {
            div()
                .font_family(MONO)
                .text_size(px(TINY))
                .text_color(rgb(pal().soft))
                .truncate()
                .child(key.label())
        });
        let base = div()
            .id(("pad", id))
            .relative()
            .when_some(progress, |v, p| v.child(playback_fill(p)))
            .flex_1()
            .min_w_0()
            .rounded(px(RAD))
            .bg(rgb(pal().tile))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(pal().hover)))
            .active(|s| s.opacity(0.83));
        let base = if tiles {
            base.flex()
                .flex_col()
                .justify_between()
                .h(px(PAD_TILE))
                .p(px(SM))
                .pr(px(XXS))
                .pt(px(XXS + 2.))
                .child(row().justify_between().child(key).child(options))
                .child(
                    col()
                        .min_w_0()
                        .pr(px(XXS))
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(TITLE))
                                .child(pad.title().to_string()),
                        )
                        .children(shortcut),
                )
        } else {
            base.flex()
                .items_center()
                .gap(px(XS))
                .h(px(PAD_HEIGHT))
                .px(px(XS))
                .child(key)
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(pad.title().to_string()))
                        .children(shortcut),
                )
                .when(active, |v| v.child(icon(Glyph::Stop, BODY, pal().accent)))
                .child(options)
        };
        base.on_mouse_down(MouseButton::Right, cx.listener(move |s, e: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            s.open_popup(e.position, Target::Pad(id), cx);
        }))
        .on_click(cx.listener(move |s, _, _, cx| {
            s.trigger(id, cx);
        }))
    }

    fn tab(&self, which: Tab, glyph: Glyph, text: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = self.tab == which;
        button(match which {
            Tab::Board => "tab-board",
            Tab::Market => "tab-market",
        })
        .h(px(BUTTON))
        .text_size(px(BODY))
        .when(on, |b| {
            b.bg(rgb(pal().tile))
                .text_color(rgb(pal().text))
        })
        .when(!on, |b| b.text_color(rgb(pal().soft)))
        .child(icon(glyph, MD, if on { pal().text } else { pal().soft }))
        .child(text)
        .on_click(cx.listener(move |s, _, _, cx| {
            if which != Tab::Market {
                s.market.preview = None;
            }
            if which == Tab::Market {
                s.open_market(cx);
            } else {
                s.tab = which;
                cx.notify();
            }
        }))
    }

    fn market_view(&self, cx: &mut Context<Self>) -> Div {
        let m = &self.market;
        let caret = || div().flex_none().w(px(1.5)).h(px(MD)).bg(rgb(pal().accent));
        let entity = cx.entity();
        let focus = self.focus.clone();
        let input = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                window.handle_input(&focus, ElementInputHandler::new(bounds, entity), cx);
            },
        )
        .absolute()
        .size_full();
        let field = row()
            .id("search")
            .relative()
            .flex_1()
            .min_w_0()
            .gap(px(XS))
            .h(px(ROW))
            .pl(px(XS))
            .pr(px(SMALL))
            .rounded(px(RAD))
            .bg(rgb(pal().tile))
            .child(input)
            .on_click(cx.listener(|s, _, window, cx| {
                window.focus(&s.focus, cx);
            }))
            .child(icon(Glyph::Search, MD, pal().soft))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .map(|r| {
                        if m.query.is_empty() {
                            r.child(caret()).child(
                                div()
                                    .ml(px(SMALL))
                                    .truncate()
                                    .text_color(rgb(pal().soft))
                                    .child(t("Suchen …", "Search …")),
                            )
                        } else {
                            r.child(div().truncate().child(m.query.clone())).child(caret())
                        }
                    }),
            )
            .when(!m.query.is_empty(), |r| {
                r.child(
                    square("clear")
                        .size(px(LG - SMALL))
                        .child(icon(Glyph::Close, BODY, pal().soft))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.market.query.clear();
                            s.typed(cx);
                        })),
                )
            });
        let mut list = col()
            .id("sounds")
            .overflow_y_scroll()
            .track_scroll(&m.scroll)
            .gap(px(XXS))
            .flex_1()
            .min_h_0();
        let tiles = self.settings.market_tiles;
        let results = m.results(&self.settings);
        list = list.children(sound_rows(&results, if tiles { self.columns } else { 1 }, |i, &sound| {
            let playing = self.previewing(&sound.audio);
            let waiting = playing && matches!(m.preview, Some((_, None)));
            let saving = m.saving.contains(&sound.audio);
            let added = on_board(&self.settings, sound);
            let (play, add, menu) = (sound.clone(), sound.clone(), sound.clone());
            let progress = m.preview.as_ref()
                .filter(|_| playing)
                .and_then(|(_, player)| player.as_ref().map(Preview::progress));
            row()
                .id(("sound", i))
                .relative()
                .when_some(progress, |v, p| v.child(playback_fill(p)))
                .flex_1()
                .min_w_0()
                .gap(px(XS))
                .h(px(PAD_HEIGHT))
                .pl(px(XS))
                .pr(px(XXS))
                .rounded(px(RAD))
                .bg(rgb(pal().tile))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(pal().hover)))
                .active(|s| s.opacity(0.83))
                .child(
                    center()
                        .flex_none()
                        .size(px(KEY))
                        .rounded(px(RAD_SM))
                        .bg(rgb(pal().base))
                        .map(|v| {
                            if waiting {
                                v.child(loading_spinner())
                            } else if playing {
                                v.child(icon(Glyph::Stop, LABEL, pal().accent))
                            } else {
                                v.child(icon(Glyph::Play, LABEL, pal().light))
                            }
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(sound.title.clone()),
                )
                .child(
                    button(("add-sound", i)).rounded(px(RAD_SM))
                        .bg(rgb(pal().base))
                        .when(tiles, |b| b.size(px(BUTTON)).px_0())
                        .map(|b| {
                            if saving {
                                b.child(loading_spinner())
                            } else {
                                b.child(icon(if added { Glyph::Check } else { Glyph::Plus }, TITLE, pal().accent))
                            }
                        })
                        .when(!tiles, |b| b.child(if added {
                            t("Im Board", "On board")
                        } else {
                            t("Hinzufügen", "Add")
                        }))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            cx.stop_propagation();
                            s.add_sound(add.clone(), cx);
                        })),
                )
                .on_mouse_down(MouseButton::Right, cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    s.open_popup(e.position, Target::Sound(menu.clone()), cx);
                }))
                .on_click(cx.listener(move |s, _, _, cx| s.preview(play.clone(), cx)))
        }));
        let loading = m.pending || m.active_feeds().any(|(_, f)| f.loading);
        let more = m.active_feeds().any(|(_, f)| !f.exhausted && !f.failed);
        let failed: Vec<_> = m.active_feeds().filter(|(_, f)| f.failed)
            .map(|(source, _)| source.name()).collect();
        let filters = m.filters;
        let active = filters != Filters::default();
        if loading {
            list = list.child(center().flex_none().p(px(XS)).child(label(t("Lädt …", "Loading …"))));
        } else {
            if results.is_empty() && failed.is_empty() {
                let filtered = m.active_feeds().any(|(_, f)| !f.sounds.is_empty());
                list = list.child(center().flex_none().p(px(XS)).child(label(if filtered {
                    t("Keine Treffer mit diesen Filtern.", "No matches with these filters.")
                } else {
                    t("Nichts gefunden.", "Nothing found.")
                })));
            }
            if !failed.is_empty() {
                list = list.child(center().flex_none().gap(px(XS))
                    .child(label(format!("{} {}", failed.join(", "), t("nicht erreichbar", "unavailable"))))
                    .child(button("retry").bg(rgb(pal().tile))
                        .child(icon(Glyph::Reload, MD, pal().light))
                        .child(t("Nochmal", "Retry"))
                        .on_click(cx.listener(|s, _, _, cx| s.retry_search(cx)))));
            }
            if more {
                list = list.child(center().flex_none().p(px(XS)).child(
                    button("more").bg(rgb(pal().tile))
                        .child(t("Mehr laden", "Load more"))
                        .on_click(cx.listener(|s, _, _, cx| s.search(false, cx))),
                ));
            }
        }
        col()
            .flex_1()
            .min_h_0()
            .gap(px(XS))
            .child(
                row()
                    .flex_none()
                    .gap(px(SMALL))
                    .child(field)
                    .child(button("filters").h(px(ROW)).bg(rgb(pal().tile))
                        .when(active, |b| b.bg(rgb(pal().active)).text_color(rgb(pal().accent)))
                        .child(icon(Glyph::Sliders, MD, if active { pal().accent } else { pal().light }))
                        .child(t("Filter", "Filters"))
                        .when_some(filters.source, |b, source| b.child(source.name()))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.panel = Some(Panel::Filters(s.market.filters));
                            cx.notify();
                        })))
                    .child(self.layout_button(cx).bg(rgb(pal().tile)).size(px(ROW)))
                    .child(button("paste-link").h(px(ROW)).bg(rgb(pal().tile))
                        .child(icon(Glyph::Link, TITLE, pal().light))
                        .child(t("Link einfügen", "Paste link"))
                        .on_click(cx.listener(|s, _, _, cx| s.paste_link(cx)))),
            )
            .child(list)
    }

    fn clip_options(&self, pad: &Pad, action: ClipAction, mods: Modifiers, cx: &mut Context<Self>) -> Div {
        let id = pad.id;
        let shortcut = self.settings.shortcuts.get(&pad.identity());
        let heading = match action {
            ClipAction::Delete => t("Datei endgültig löschen?", "Permanently delete file?"),
            ClipAction::Remove => t("Vom Soundboard entfernen?", "Remove from soundboard?"),
            _ => pad.title(),
        };
        let mut panel = col()
            .occlude()
            .bg(rgb(pal().field))
            .rounded(px(RAD))
            .w(px(DIALOG_WIDTH))
            .p(px(SM))
            .gap(px(XS))
            .child(row().gap(px(XS))
                .child(title(heading.to_string()).flex_1().min_w_0().truncate())
                .child(square("close-clip")
                    .child(icon(Glyph::Close, MD, pal().text))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.editor = None;
                        s.message = None;
                        cx.notify();
                    }))));
        let back = button("back")
            .bg(rgb(pal().tile))
            .child(t("Abbrechen", "Cancel"))
            .on_click(cx.listener(move |s, _, _, cx| s.open_clip(id, ClipAction::Options, cx)));
        match action {
            ClipAction::Options => {
                let option = |name: &'static str, glyph, heading: String, hint: &'static str, next, cx: &mut Context<Self>| {
                    let delete = next == ClipAction::Delete;
                    button(name)
                        .h(px(ACTION_HEIGHT))
                        .rounded(px(RAD_SM))
                        .bg(rgb(pal().tile))
                        .px(px(SM))
                        .gap(px(SM))
                        .child(icon(glyph, MD, if delete { pal().danger } else { pal().light }))
                        .child(col().flex_1().min_w_0().gap(px(SMALL))
                            .child(div().text_size(px(BODY)).text_color(rgb(if delete { pal().danger } else { pal().text }))
                                .font_weight(FontWeight::SEMIBOLD).child(heading))
                            .child(label(hint)))
                        .child(icon(Glyph::Next, MD, pal().soft))
                        .on_click(cx.listener(move |s, _, _, cx| s.open_clip(id, next, cx)))
                };
                let heading = match shortcut {
                    Some(key) => format!("{} · {}", t("Kürzel ändern", "Change shortcut"), key.label()),
                    None => t("Tastenkürzel festlegen", "Set keyboard shortcut").to_string(),
                };
                let hint = if shortcut.is_some() && !self.bindings.contains_key(&id) {
                    t("Kürzel belegt. Wähle ein anderes.", "Shortcut in use. Choose another.")
                } else {
                    t("Startet und stoppt den Sound auch im Spiel.", "Play or stop the sound even while gaming.")
                };
                panel = panel.child(option("assign", Glyph::Keyboard, heading, hint, ClipAction::Record(None), cx));
                panel = panel
                    .child(label(t("Lautstärke dieses Sounds", "Volume for this sound")))
                    .child(self.slider(Gain::Clip(id), cx));
                let hint = if pad.file.is_some() {
                    t("Die Datei bleibt auf deinem PC.", "The file stays on your PC.")
                } else {
                    t("Blendet diesen Standardsound dauerhaft aus.", "Permanently hide this built-in sound.")
                };
                panel = panel.child(option("remove", Glyph::Remove,
                    t("Vom Soundboard entfernen", "Remove from soundboard").into(),
                    hint, ClipAction::Remove, cx));
                if pad.deletable() {
                    panel = panel.child(option("confirm-delete", Glyph::Trash,
                        t("Datei löschen", "Delete file").into(),
                        t("Entfernt den Sound und löscht die Datei.", "Remove the sound and delete its file."),
                        ClipAction::Delete, cx));
                }
            }
            ClipAction::Record(pending) => {
                let mut held = Vec::new();
                if mods.control { held.push(t("Strg", "Ctrl")); }
                if mods.alt { held.push("Alt"); }
                if mods.shift { held.push(t("Umschalt", "Shift")); }
                let display = if !held.is_empty() {
                    format!("{} + …", held.join(" + "))
                } else if let Some(key) = pending {
                    key.label()
                } else {
                    t("Jetzt Kürzel drücken", "Press a shortcut now").to_string()
                };
                panel = panel
                    .on_modifiers_changed(cx.listener(|_, _, _, cx| cx.notify()))
                    .child(center().bg(rgb(pal().tile)).rounded(px(RAD_SM)).gap(px(XS))
                        .h(px(ACTION_HEIGHT))
                        .child(icon(Glyph::Keyboard, MD, pal().accent))
                        .child(title(display)))
                    .child(t("Zum Beispiel Strg+K, Alt+7 oder F8.", "Try Ctrl+K, Alt+7 or F8."))
                    .child(label(t("Das Kürzel gilt auch in anderen Apps.", "This shortcut also works in other apps.")))
                    .child(row().justify_end().gap(px(XS))
                        .when(shortcut.is_some(), |v| v.child(button("unbind")
                            .child(t("Kürzel entfernen", "Remove shortcut"))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.bind(id, None);
                                cx.notify();
                            }))))
                        .child(back)
                        .when_some(pending, |r, key| r.child(button("save-shortcut")
                            .bg(rgb(pal().active)).text_color(rgb(pal().accent))
                            .child(t("Speichern", "Save"))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.bind(id, Some(key));
                                cx.notify();
                            })))));

            }
            ClipAction::Remove | ClipAction::Delete => {
                let delete = action == ClipAction::Delete;
                let color = if delete { pal().danger } else { pal().light };
                panel = panel
                    .when(pad.file.is_none(), |v| v.child(label(pad.title().to_string())))
                    .when_some(pad.file.as_ref(), |v, path| {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        v.child(div().truncate().text_color(rgb(pal().light)).child(name.into_owned()))
                    })
                    .child(row().justify_end().gap(px(XS))
                        .child(back)
                        .child(button("confirm-action").bg(rgb(pal().tile)).text_color(rgb(color))
                            .child(icon(if delete { Glyph::Trash } else { Glyph::Remove }, MD, color))
                            .child(if delete {
                                t("Endgültig löschen", "Delete permanently")
                            } else {
                                t("Entfernen", "Remove")
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.remove(id, delete);
                                cx.notify();
                            }))));
            }
        }
        center().absolute().inset_0().top(px(HEADER)).occlude()
            .child(div().id("clip-scrim").absolute().inset_0().bg(rgba(pal().scrim))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.editor = None;
                    s.message = None;
                    cx.notify();
                })))
            .child(panel)
    }

    /// The right side: soundboard or market, then the voice rack.
    fn board(&self, cx: &mut Context<Self>) -> Div {
        let columns = if self.settings.board_tiles { self.columns } else { 1 };
        let grid = col()
            .id("clips")
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .gap(px(XXS))
            .flex_1()
            .min_h_0()
            .children(sound_rows(&self.pads, columns, |i, pad| self.pad(pad, i, cx)))
            .when(!self.settings.hidden_cues.is_empty(), |c| {
                c.child(center().flex_none().pt(px(XS)).child(button("restore-cues")
                    .bg(rgb(pal().tile))
                    .child(icon(Glyph::Reload, TITLE, pal().light))
                    .child(t("Standardsounds wiederherstellen", "Restore default sounds"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.settings.hidden_cues.clear();
                        Pad::add_cues(&mut s.pads, &mut s.next_id, &s.settings);
                        s.scroll.scroll_to_bottom();
                        s.save();
                        cx.notify();
                    }))))
            });
        let outdated = self.settings.direct
            && self
                .engine
                .as_ref()
                .is_some_and(Engine::effect_outdated);
        col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap(px(SM))
            .when_some(self.update.as_ref(), |c, update| {
                c.child(row().flex_none().gap(px(XS)).px(px(XS)).py(px(SMALL))
                    .rounded(px(RAD)).bg(rgb(pal().active))
                    .child(icon(Glyph::Download, MD, pal().accent))
                    .child(div().flex_1().text_size(px(LABEL))
                        .child(format!("Fono {} {}", update.version, t("ist bereit", "is ready"))))
                    .child(button("install-update").bg(rgb(pal().tile))
                        .child(t("Installieren und neu starten", "Install and restart"))
                        .on_click(cx.listener(|s, _, _, cx| s.install_update(cx))))
                    .child(square("later")
                        .child(icon(Glyph::Close, MD, pal().light))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.update = None;
                            cx.notify();
                        }))))
            })
            .when(outdated, |c| {
                c.child(
                    row()
                        .flex_none()
                        .gap(px(XS))
                        .p(px(XS))
                        .rounded(px(RAD))
                        .bg(rgb(pal().active))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(LABEL))
                                .child(t("Damit Discord Pegel und Effekte hört, den Mikrofoneffekt einmal aktualisieren.", "Update the microphone effect once so Discord hears levels and effects.")),
                        )
                        .child(
                            center()
                                .id("update")
                                .flex_none()
                                .h(px(BUTTON))
                                .px(px(SM))
                                .rounded(px(RAD))
                                .cursor_pointer()
                                .text_size(px(LABEL))
                                .bg(rgb(pal().accent))
                                .text_color(rgb(pal().ink))
                                .font_weight(FontWeight::SEMIBOLD)
                                .hover(|b| b.bg(rgb(pal().accent_hover)))
                                .active(|b| b.opacity(0.75))
                                .child(if self.setting_up { t("Warte …", "Wait …") } else { t("Aktualisieren", "Update") })
                                .on_click(cx.listener(|s, _, _, cx| s.setup_direct(cx))),
                        ),
                )
            })
            .map(|c| match self.tab {
                Tab::Board => c
                    .child(
                        row()
                            .flex_none()
                            .justify_end()
                            .gap(px(SMALL))
                            .child(self.layout_button(cx).bg(rgb(pal().field)).size(px(ROW)))
                            .child(
                                button("add")
                                    .h(px(ROW))
                                    .bg(rgb(pal().field))
                                    .child(icon(Glyph::Plus, TITLE, pal().light))
                                    .child(if self.importing { t("Lädt …", "Loading …") } else { t("Hinzufügen", "Add") })
                                    .on_click(cx.listener(|s, _, _, cx| s.import(cx))),
                            )
                            .child(
                                button("stop-all")
                                    .h(px(ROW))
                                    .bg(rgb(pal().field))
                                    .child(icon(Glyph::Stop, BODY, pal().light))
                                    .child(t("Alle stoppen", "Stop all"))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.stop_clips();
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(fade("board", grid)),
                Tab::Market => c.child(fade("market", self.market_view(cx))),
            })
            .when(!self.rack_below, |c| c.child(self.rack(cx)))
    }

    fn filter_panel(&self, draft: Filters, cx: &mut Context<Self>) -> Div {
        let source_button = |id: &'static str, text: &'static str, selected: bool, next: Filters| {
            button(id)
                .flex_1()
                .h(px(BUTTON))
                .rounded(px(RAD_SM))
                .when(selected, |b| b.bg(rgb(pal().hover)).text_color(rgb(pal().text)))
                .when(!selected, |b| b.text_color(rgb(pal().soft)))
                .child(text)
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.panel = Some(Panel::Filters(next));
                    cx.notify();
                }))
        };
        let option = |id: &'static str, text: &'static str, on: bool, next: Filters| {
            row()
                .id(id)
                .justify_between()
                .gap(px(SM))
                .h(px(LG + SM))
                .px(px(SM))
                .rounded(px(RAD_SM))
                .cursor_pointer()
                .hover(|v| v.bg(rgb(pal().hover)))
                .text_color(rgb(if on { pal().text } else { pal().light }))
                .child(div().flex_1().min_w_0().truncate().child(text))
                .child(switch(on))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.panel = Some(Panel::Filters(next));
                    cx.notify();
                }))
        };
        col()
            .gap(px(SM))
            .child(
                row()
                    .p(px(2.))
                    .gap(px(2.))
                    .rounded(px(RAD))
                    .bg(rgb(pal().tile))
                    .child(source_button("filter-all-sources", t("Alle", "All"), draft.source.is_none(), Filters { source: None, ..draft }))
                    .child(source_button("filter-uwupad", "uwupad", draft.source == Some(Source::Uwupad), Filters { source: Some(Source::Uwupad), ..draft }))
                    .child(source_button("filter-myinstants", "Myinstants", draft.source == Some(Source::Myinstants), Filters { source: Some(Source::Myinstants), ..draft })),
            )
            .child(
                col()
                    .p(px(2.))
                    .rounded(px(RAD))
                    .bg(rgb(pal().tile))
                    .child(option("title-only", t("Alle Suchwörter im Titel", "All search terms in title"), draft.title, Filters { title: !draft.title, ..draft }))
                    .child(option("hide-added", t("Sounds im Board ausblenden", "Hide sounds on board"), draft.hide_added, Filters { hide_added: !draft.hide_added, ..draft }))
                    .child(option("alphabetical", t("Alphabetisch sortieren", "Sort A–Z"), draft.alphabetical, Filters { alphabetical: !draft.alphabetical, ..draft })),
            )
            .child(
                row()
                    .justify_end()
                    .gap(px(SMALL))
                    .child(button("reset-filters").h(px(ROW)).px(px(SM)).bg(rgb(pal().tile))
                        .child(t("Zurücksetzen", "Reset"))
                        .on_click(cx.listener(|s, _, _, cx| { s.panel = Some(Panel::Filters(Filters::default())); cx.notify(); })))
                    .child(center().id("apply-filters").h(px(ROW)).px(px(SM)).rounded(px(RAD)).cursor_pointer()
                        .text_size(px(LABEL)).bg(rgb(pal().accent)).text_color(rgb(pal().ink)).font_weight(FontWeight::SEMIBOLD)
                        .hover(|b| b.bg(rgb(pal().accent_hover))).active(|b| b.opacity(0.75))
                        .child(t("Anwenden", "Apply"))
                        .on_click(cx.listener(move |s, _, _, cx| s.apply_filters(draft, cx)))),
            )
    }

    fn playback_panel(&self, cx: &mut Context<Self>) -> Div {
        let choices = [
            (Playback::Replace, t("Vorherigen Sound stoppen und neuen abspielen", "Stop the previous sound and play the new one")),
            (Playback::Overlay, t("Neuen Sound über den anderen abspielen", "Play the new sound over the other")),
            (Playback::Stop, t("Aktuellen Sound stoppen", "Stop the current sound")),
        ];
        col().gap(px(XS)).child(label(t(
            "Verhalten beim Klick auf einen Sound",
            "What happens when you click a sound",
        ))).child(col().gap(px(SMALL)).children(
            choices.into_iter().enumerate().map(|(i, (mode, text))| {
                button(("playback-choice", i)).justify_between().w_full().h(px(ROW)).px(px(SM))
                    .rounded(px(RAD_SM)).bg(rgb(if self.settings.playback == mode { pal().active } else { pal().tile }))
                    .text_color(rgb(if self.settings.playback == mode { pal().accent } else { pal().light }))
                    .child(text)
                    .when(self.settings.playback == mode, |v| v.child(icon(Glyph::Check, MD, pal().accent)))
                    .on_click(cx.listener(move |s, _, _, cx| s.set_playback(mode, cx)))
            })
        ))
    }

    fn guide(&self, panel: Panel, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let phones = panel == Panel::Headphones;
        let (choice, device, heading, hint) = if phones {
            (Choice::Phones, self.devices.phones.iter().find(|d| d.id == self.settings.phones),
             t("1 von 3 · Kopfhörer", "1 of 3 · Headphones"),
             t("Stell die Kopfhörer leise und teste den Ping. Du solltest ihn nur dort hören.",
               "Turn down your headphones and test the ping. You should only hear it there."))
        } else {
            (Choice::Mic, self.devices.selectable_mics(self.settings.direct).find(|d| d.id == self.settings.mic),
             t("2 von 3 · Mikrofon", "2 of 3 · Microphone"),
             t("Setz die Kopfhörer auf. Starte den Test und sprich kurz. Hörst du dich? Dann geht es weiter.",
               "Put on your headphones. Start the test and speak. If you hear yourself, continue."))
        };
        let name = device.map(|d| d.short()).unwrap_or(t("Gerät auswählen", "Choose device"));
        let test = button("test-device").bg(rgb(pal().tile)).text_color(rgb(pal().text));
        let mut body = col().id("guide-body").gap(px(XS))
            .max_h(window.viewport_size().height - px(HEADER + BUTTON + SM * 5.))
            .overflow_y_scroll()
            .child(row().justify_between().flex_none()
                .child(title(heading))
                .child(button("skip-guide").child(t("Überspringen", "Skip"))
                    .on_click(cx.listener(|s, _, _, cx| { s.close_panel(); cx.notify(); }))))
            .child(label(hint).text_color(rgb(pal().light)).flex_none())
            .child(row().flex_none().id("guide-selector").child(self.select(choice, name, cx)));
        if phones {
            body = body.child(test.child(t("Ping abspielen", "Play ping"))
                .on_click(cx.listener(|s, _, _, cx| { s.test_output(); cx.notify(); })))
                .child(label(t("Kein Ton? Prüfe das Gerät und die Soundboard-Lautstärke.",
                    "No sound? Check the device and soundboard volume.")).flex_none())
                .child(button("next").bg(rgb(pal().active)).text_color(rgb(pal().accent))
                    .child(t("Weiter zum Mikrofon", "Next: microphone"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.stop_test();
                        s.message = None;
                        s.panel = Some(Panel::Microphone);
                        cx.notify();
                    })));
        } else {
            body = body.child(row().gap(px(XS)).flex_none()
                .child(test.child(if self.test_monitor {
                    t("Test stoppen", "Stop test")
                } else if self.monitor {
                    t("Mithören aktiv", "Monitor on")
                } else { t("Stimme testen", "Test voice") })
                .on_click(cx.listener(|s, _, _, cx| {
                    if s.test_monitor {
                        s.stop_test();
                    } else if !s.monitor && !s.live() {
                        s.monitor = true;
                        s.start(false, cx);
                        s.test_monitor = s.monitor;
                    }
                    cx.notify();
                })))
                .child(meter(self.meter)))
                .child(label(if self.muted {
                    t("Dein Mikrofon ist in Fono stummgeschaltet.", "Your mic is muted in Fono.")
                } else {
                    t("Für lokale Sounds brauchst du keine Zusatzsoftware.",
                      "Local sounds need no extra software.")
                }).flex_none())
                .child(row().justify_between().flex_none()
                    .child(button("back").child(t("Zurück", "Back"))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.stop_test();
                            s.message = None;
                            s.panel = Some(Panel::Headphones);
                            cx.notify();
                        })))
                    .child(button("next").bg(rgb(pal().active)).text_color(rgb(pal().accent))
                        .child(t("Weiter zu Discord", "Next: Discord"))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.stop_test();
                            s.message = None;
                            s.refresh();
                            s.panel = Some(Panel::Discord);
                            cx.notify();
                        }))));
        }
        body
    }

    fn guide_route(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let route = self.devices.route(&self.settings).filter(|_| !self.settings.direct);
        let hint = if let Some(route) = route {
            let name = route.capture_name();
            let auto = self.settings.auto_discord;
            if crate::lang::english() {
                format!("In Discord, choose {name} as the input device. {}", if auto {
                    "The mix then starts by itself."
                } else { "Then click Start mix." })
            } else {
                format!("Wähle in Discord als Eingabegerät „{name}“. {}", if auto {
                    "Der Mix startet dann von selbst."
                } else { "Klicke danach auf „Mix starten“." })
            }
        } else {
            t("Wie soll dein Mix zu Discord kommen?", "How should your mix reach Discord?").to_string()
        };
        col().id("guide-body").gap(px(XS))
            .max_h(window.viewport_size().height - px(HEADER + BUTTON + SM * 5.))
            .overflow_y_scroll()
            .child(row().justify_between().flex_none()
                .child(title(t("3 von 3 · Discord", "3 of 3 · Discord")))
                .child(button("skip-guide").child(t("Überspringen", "Skip"))
                    .on_click(cx.listener(|s, _, _, cx| { s.close_panel(); cx.notify(); }))))
            .child(label(hint).text_color(rgb(pal().light)).flex_none())
            .child(col().flex_none().gap(px(SMALL)).children(
                self.route_options().into_iter().enumerate()
                    .map(|(i, option)| self.option(Choice::Cable, i, option, cx))
                    .collect::<Vec<_>>()))
            .when(self.devices.routes.is_empty(), |v| v.child(self.cable_download(cx)))
            .child(row().justify_between().flex_none()
                .child(button("back").child(t("Zurück", "Back"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.message = None;
                        s.panel = Some(Panel::Microphone);
                        cx.notify();
                    })))
                .child(button("chat").bg(rgb(pal().tile)).child(t("Anleitung", "Instructions"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.close_panel();
                        s.panel = Some(Panel::Help);
                        cx.notify();
                    })))
                .child(button("finish").bg(rgb(pal().active)).text_color(rgb(pal().accent))
                    .child(t("Zum Soundboard", "Soundboard"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.close_panel();
                        s.tab = Tab::Board;
                        cx.notify();
                    }))))
    }

    fn cable_download(&self, cx: &mut Context<Self>) -> impl IntoElement {
        button("get-cable").bg(rgb(pal().tile))
            .child(t("VB-CABLE herunterladen ↗", "Download VB-CABLE ↗"))
            .on_click(cx.listener(|_, _, _, cx| cx.open_url("https://vb-audio.com/Cable/")))
    }

    /// The direct mix first, then every complete cable. `choose` relies on this order.
    fn route_options(&self) -> Vec<(String, String, bool)> {
        std::iter::once((
            t("Wie Mikrofon", "Same as mic").to_string(),
            t("Direkt im Mikrofon. Braucht Equalizer APO.", "Right in your mic. Needs Equalizer APO.").to_string(),
            self.settings.direct,
        ))
        .chain(self.devices.routes.iter().map(|r| {
            (
                r.capture_name().to_string(),
                format!("{} {}. {}", t("Über", "Via"), r.label,
                    t("Keine weitere Einrichtung.", "No further setup.")),
                !self.settings.direct && self.settings.route.as_ref() == Some(&r.pair()),
            )
        }))
        .collect()
    }

    fn option(&self, which: Choice, i: usize, (name, subtitle, selected): (String, String, bool),
        cx: &mut Context<Self>) -> Stateful<Div> {
        row()
            .id(("device", i))
            .p(px(XS))
            .flex_none()
            .justify_between()
            .cursor_pointer()
            .rounded(px(RAD))
            .when(selected, |s| s.bg(rgb(pal().active)))
            .hover(|s| s.bg(rgb(pal().hover)))
            .child(
                col()
                    .gap(px(SMALL))
                    .min_w_0()
                    .child(div().child(name))
                    .when(!subtitle.is_empty(), |v| {
                        v.child(label(subtitle).text_color(rgb(pal().light)))
                    }),
            )
            .when(selected, |v| v.child(icon(Glyph::Check, MD, pal().accent)))
            .on_click(cx.listener(move |s, _, _, cx| s.choose(which, i, cx)))
    }

    fn app_panel(&self, panel: Panel, window: &Window, cx: &mut Context<Self>) -> Div {
        let close = |s: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
            s.close_panel();
            cx.notify();
        };
        let (heading, glyph, body) = match panel {
            Panel::Filters(draft) => (
                t("Filter", "Filters"), Glyph::Sliders, self.filter_panel(draft, cx).into_any_element()
            ),
            Panel::Headphones | Panel::Microphone => (
                t("Willkommen bei Fono", "Welcome to Fono"), Glyph::Mark,
                self.guide(panel, window, cx).into_any_element()
            ),
            Panel::Discord => (
                t("Willkommen bei Fono", "Welcome to Fono"), Glyph::Mark,
                self.guide_route(window, cx).into_any_element()
            ),
            Panel::Help => {
                let step = |heading: &'static str, text: &'static str| {
                    col().flex_none().gap(px(SMALL))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(heading))
                        .child(label(text).text_color(rgb(pal().light)))
                };
                let steps = col().id("help-steps")
                    .max_h(window.viewport_size().height - px(HEADER + BUTTON + SM * 5.))
                    .overflow_y_scroll().gap(px(SM))
                    .child(button("guide").bg(rgb(pal().active)).text_color(rgb(pal().accent))
                        .child(t("Kopfhörer und Mikrofon testen", "Test headphones and mic"))
                        .on_click(cx.listener(|s, _, _, cx| {
                            if s.live() || s.settings.manual_live {
                                s.message = Some(t("Beende zuerst den Anruf und stoppe den Mix.",
                                    "End your call and stop the mix first.").into());
                            } else {
                                s.panel = Some(Panel::Headphones);
                            }
                            cx.notify();
                        })))
                    .when(self.settings.direct, |v| v
                        .child(step(t("1. Geräte wählen", "1. Choose devices"),
                            t("Wähle Mikrofon und Kopfhörer. Wähle in der Zeile „Discord“ die Option „Wie Mikrofon“.",
                              "Choose your mic and headphones. In the Discord row, select Same as mic.")))
                        .child(step(t("Vor der Installation", "Before installing"),
                            t("Equalizer APO 1.4.2 deaktiviert Protected AudioDG systemweit bis zur Deinstallation. Das kann geschützte Medien betreffen. Sichere vorhandene Filter.",
                              "Equalizer APO 1.4.2 disables Protected AudioDG system-wide until uninstalled. This may affect protected media. Back up existing filters.")))
                        .child(button("apo").bg(rgb(pal().tile))
                            .child(t("Equalizer APO herunterladen ↗", "Download Equalizer APO ↗"))
                            .on_click(cx.listener(|_, _, _, cx| cx.open_url("https://sourceforge.net/projects/equalizerapo/files/1.4.2/"))))
                        .child(step(t("2. Mikrofon einrichten", "2. Set up your mic"),
                            t("Installiere Equalizer APO separat. Klicke in Fono auf „Einrichten“. Wähle im Device Selector unter „Aufnahmegeräte“ nur dein Mikrofon und bestätige mit OK.",
                              "Install Equalizer APO separately. Click Set up in Fono. In Device Selector, select only your mic under Capture devices and click OK.")))
                        .child(step(t("3. In Discord testen", "3. Test in Discord"),
                            t("Wähle in Discord dasselbe Eingabegerät. Starte den Mix. Prüfe außerhalb eines Anrufs im Discord-Mikrofontest erst deine Stimme, dann einen Soundboard-Clip.",
                              "Select the same input in Discord. Start the mix. Outside a call, use Discord’s mic test to check your voice, then a soundboard clip.")))
                        .child(step(t("Nur du hörst den Sound?", "Only you can hear it?"),
                            t("Schalte in Discord „Systemeingabeverarbeitung umgehen“ aus. Aktiviere die Audioverbesserungen für das Mikrofon in Windows. Das Vorhören im Markt läuft nur über Kopfhörer.",
                              "Turn off Bypass system input processing in Discord. Enable audio enhancements for your mic in Windows. Market previews only play through headphones.")))
                        .child(step(t("Lieber mit virtuellem Kabel?", "Prefer a virtual cable?"),
                            t("Installiere VB-CABLE und wähle in der Zeile „Discord“ den Eintrag „CABLE Output“. Dafür brauchst du kein Equalizer APO.",
                              "Install VB-CABLE and choose CABLE Output in the Discord row. This works without Equalizer APO.")))
                        .child(self.cable_download(cx)))
                    .when(!self.settings.direct, |v| v
                        .child(step(t("1. Geräte wählen", "1. Choose devices"),
                            t("Wähle Mikrofon und Kopfhörer. Wähle in der Zeile „Discord“ dein Kabel, bei VB-CABLE „CABLE Output“.",
                              "Choose your mic and headphones. In the Discord row, select your cable. For VB-CABLE, that is CABLE Output.")))
                        .when(self.devices.routes.is_empty(), |v| v.child(self.cable_download(cx)))
                        .child(step(t("2. In Discord testen", "2. Test in Discord"),
                            t("Wähle in Discord dasselbe Eingabegerät. Starte den Mix. Prüfe außerhalb eines Anrufs im Discord-Mikrofontest erst deine Stimme, dann einen Soundboard-Clip.",
                              "Select the same input in Discord. Start the mix. Outside a call, use Discord’s mic test to check your voice, then a soundboard clip.")))
                        .child(step(t("Mix von selbst starten", "Start the mix by itself"),
                            t("Mit „Discord-Automatik“ in der Zeile „Discord“ startet der Mix, sobald Discord das Kabel nutzt. Für Spiele klickst du auf „Mix starten“.",
                              "With Discord auto in the Discord row, the mix starts once Discord uses the cable. For games, click Start mix.")))
                        .child(step(t("Ohne Kabel", "Without a cable"),
                            t("Wähle in der Zeile „Discord“ die Option „Wie Mikrofon“. Dafür brauchst du Equalizer APO.",
                              "In the Discord row, select Same as mic. This needs Equalizer APO."))));
                (t("Hilfe", "Help"), Glyph::Help, steps.into_any_element())
            }
            Panel::Info => {
                let detail = |name: &'static str, value: &'static str| {
                    row().h(px(ROW)).px(px(SM)).flex_none()
                        .justify_between()
                        .child(label(name).text_color(rgb(pal().light)))
                        .child(div().text_color(rgb(pal().text)).child(value))
                };
                let checking = matches!(self.update_status, UpdateStatus::Checking);
                let status = match &self.update_status {
                    UpdateStatus::Idle | UpdateStatus::Checking => None,
                    UpdateStatus::NoUpdate => Some(t("Kein Update verfügbar.", "No update available.").to_string()),
                    UpdateStatus::Failed => Some(t("Prüfung fehlgeschlagen. Bitte erneut versuchen.",
                                                   "Update check failed. Try again.").to_string()),
                    UpdateStatus::Available(version) => Some(format!("Fono {version} {}",
                        t("ist verfügbar.", "is available."))),
                };
                let details = col().gap(px(XS))
                    .child(label(t("Mikrofon, Stimmeffekte und Soundboard für Windows",
                                   "Microphone, voice effects and soundboard for Windows")))
                    .child(col().rounded(px(RAD)).bg(rgb(pal().tile))
                        .child(detail(t("Version", "Version"), env!("CARGO_PKG_VERSION")))
                        .child(detail(t("Build", "Build"), if cfg!(debug_assertions) {
                            t("Entwicklung", "Development")
                        } else { t("Release", "Release") }))
                        .child(detail(t("Audioweg", "Audio route"), if self.settings.direct {
                            t("Direkt über Mikrofon", "Direct via mic")
                        } else { t("Virtuelles Kabel", "Virtual cable") })))
                    .when_some(status, |v, text| v.child(label(text).text_color(rgb(pal().light))))
                    .child(button("check-updates").bg(rgb(pal().tile))
                        .child(icon(Glyph::Reload, TITLE, if checking { pal().soft } else { pal().accent }))
                        .child(if checking {
                            t("Suche nach Updates …", "Checking for updates …")
                        } else {
                            t("Nach Updates suchen", "Check for updates")
                        })
                        .when(!checking, |b| b.on_click(cx.listener(|s, _, _, cx| s.check_updates(cx)))))
                    .when(!checking && self.update.is_some(), |v| v.child(
                        button("info-install").bg(rgb(pal().active)).text_color(rgb(pal().accent))
                            .child(t("Installieren und neu starten", "Install and restart"))
                            .on_click(cx.listener(|s, _, _, cx| s.install_update(cx)))
                    ));
                (t("Über Fono", "About Fono"), Glyph::Mark, details.into_any_element())
            }
            Panel::Playback => (
                t("Abspielverhalten", "Playback behavior"), Glyph::Speaker,
                self.playback_panel(cx).into_any_element()
            ),
        };
        center().absolute().inset_0().top(px(HEADER)).occlude()
            .child(div().id("panel-backdrop").absolute().inset_0().bg(rgba(pal().scrim))
                .on_click(cx.listener(close)))
            .child(col().occlude().bg(rgb(pal().field)).rounded(px(RAD))
                .w(px(DIALOG_WIDTH)).p(px(MD)).pt(px(SM)).gap(px(SM))
                .child(row().h(px(ROW)).gap(px(XS))
                    .child(if matches!(glyph, Glyph::Mark) {
                        app_icon(MD).into_any_element()
                    } else {
                        icon(glyph, MD, pal().light).into_any_element()
                    })
                    .child(title(heading).flex_1())
                    .child(square("close-panel").mr(px(-XXS)).rounded(px(RAD_SM))
                        .child(icon(Glyph::Close, TITLE, pal().soft))
                        .on_click(cx.listener(close))))
                .child(body))
    }

    fn dialog(&self, which: Choice, window: &Window, cx: &mut Context<Self>) -> Div {
        let (heading, options): (&str, Vec<(String, String, bool)>) = match which {
            Choice::Mic => (
                t("Mikrofon", "Microphone"),
                self.devices
                    .selectable_mics(self.settings.direct)
                    .map(|d| (d.name.clone(), String::new(), d.id == self.settings.mic))
                    .collect(),
            ),
            Choice::Phones => (
                t("Kopfhörer", "Headphones"),
                self.devices
                    .phones
                    .iter()
                    .map(|d| (d.name.clone(), String::new(), d.id == self.settings.phones))
                    .collect(),
            ),
            Choice::Cable => (
                t("Eingang in Discord und Spielen", "Input in Discord and games"),
                self.route_options(),
            ),
        };
        let limit = window.viewport_size().height
            - px(HEADER
                + 84.
                + if which == Choice::Cable && !self.settings.direct {
                    44.
                } else {
                    0.
                }
                + if which == Choice::Cable && self.devices.routes.is_empty() {
                    BUTTON + XS
                } else {
                    0.
                });
        let mut list = col()
            .id("options")
            .max_h(limit)
            .overflow_y_scroll()
            .gap(px(SMALL));
        if options.is_empty() {
            list=list.child(label(t("Kein aktives Gerät gefunden.", "No active device found.")).p(px(XS)));
        }
        for (i, option) in options.into_iter().enumerate() {
            list = list.child(self.option(which, i, option, cx));
        }
        center()
            .absolute()
            .inset_0()
            .top(px(HEADER))
            .occlude()
            .child(
                div()
                    .id("scrim")
                    .absolute()
                    .inset_0()
                    .bg(rgba(pal().scrim))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.menu = None;
                        cx.notify();
                    })),
            )
            .child(
                col()
                    .occlude()
                    .bg(rgb(pal().field))
                    .rounded(px(RAD))
                    .w(px(DIALOG_WIDTH))
                    .p(px(MD)).pt(px(SM))
                    .gap(px(XS))
                    .child(
                        row()
                            .justify_between()
                            .child(title(heading.to_string()))
                            .child(
                                row()
                                    .gap(px(SMALL))
                                    .child(
                                        square("refresh")
                                            .child(icon(Glyph::Reload, MD, pal().light))
                                            .on_click(cx.listener(|s, _, _, cx| {
                                                s.refresh();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        square("cancel")
                                            .child(icon(Glyph::Close, MD, pal().text))
                                            .on_click(cx.listener(|s, _, _, cx| {
                                                s.menu = None;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .child(list)
                    .when(which == Choice::Cable && self.devices.routes.is_empty(), |v| {
                        v.child(self.cable_download(cx))
                    })
                    .when(which == Choice::Cable && !self.settings.direct, |v| {
                        v.child(
                            row()
                                .justify_between()
                                .gap(px(XS))
                                .px(px(XS))
                                .child(
                                    col().child(t("Discord-Automatik", "Discord auto")).child(label(
                                        t("Mix starten, wenn Discord den Eingang nutzt.", "Start the mix when Discord uses the input."),
                                    )),
                                )
                                .child(
                                    toggle("auto", self.settings.auto_discord)
                                        .on_click(cx.listener(|s, _, _, cx| s.toggle_discord(cx))),
                                ),
                        )
                    }),
            )
    }
}

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Room left of the desk decides how many soundboard tiles fit in a row.
        let desk = 3. * STRIP + MASTER + 2. * XS + 4. * XS + 1.;
        let room = f32::from(window.viewport_size().width) - desk - 3. * MD;
        self.columns = (((room + XXS) / (PAD_MIN_WIDTH + XXS)).floor() as usize).max(2);
        // The voice rack sits under the soundboard and only spans the window when it does not fit there.
        let rack = 2. * SM + 3. * BUTTON + 2. * SMALL + XS + 7. * KNOB_COLUMN + 7. * SMALL;
        self.rack_below = room < rack;
        col()
            .relative()
            .track_focus(&self.focus)
            .size_full()
            .bg(rgb(pal().base))
            .text_color(rgb(pal().text))
            .font_family(FONT)
            .text_size(px(BODY))
            .line_height(relative(1.25))
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button == Some(MouseButton::Left) {
                    s.adjust(e.position, cx);
                } else {
                    s.end_drag();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| s.end_drag()))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, _| s.end_drag()))
            .child(self.bar(window, cx))
            .child(
                col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(SM))
                    .px(px(MD))
                    .pt(px(XS))
                    .pb(px(MD))
                    .child(
                        row()
                            .flex_1()
                            .min_h_0()
                            .items_start()
                            .gap(px(MD))
                            .child(self.desk(cx))
                            .child(self.board(cx).h_full()),
                    )
                    .when(self.rack_below, |c| c.child(self.rack(cx))),
            )
            .on_drop(cx.listener(|s, paths: &ExternalPaths, _, cx| {
                s.add_files(paths.paths().to_vec(), cx);
            }))
            .when(cx.has_active_drag(), |v| {
                v.child(fade(
                    "drop",
                    center()
                        .absolute()
                        .inset_0()
                        .top(px(HEADER))
                        .bg(rgba(pal().scrim))
                        .child(
                            col()
                                .items_center()
                                .gap(px(XS))
                                .p(px(LG))
                                .rounded(px(RAD))
                                .bg(rgb(pal().field))
                                .child(icon(Glyph::Download, LG, pal().accent))
                                .child(t("Audiodateien hier ablegen", "Drop audio files here")),
                        ),
                ))
            })
            .when_some(self.panel, |v, panel| {
                v.child(fade("app-panel", self.app_panel(panel, window, cx)))
            })
            .when_some(self.menu, |v, which| {
                v.child(fade("dialog", self.dialog(which, window, cx)))
            })
            .when_some(self.editor, |v, (id, action)| {
                v.when_some(self.pads.iter().find(|p| p.id == id), |v, pad| {
                    v.child(fade("clip-options", self.clip_options(pad, action, window.modifiers(), cx)))
                })
            })
            .when_some(self.popup.as_ref(), |v, popup| {
                v.child(fade("popup", self.popup_view(popup, window, cx)))
            })
            .when_some(self.message.clone(), |v, msg| {
                v.child(fade("message",
                    row()
                        .absolute()
                        .left(px(XS))
                        .right(px(XS))
                        .bottom(px(XS))
                        .occlude()
                        .p(px(XS))
                        .rounded(px(RAD))
                        .bg(rgb(pal().hover))
                        .gap(px(XS))
                        .child(div().flex_1().min_w_0().text_size(px(LABEL)).child(msg))
                        .child(
                            square("dismiss")
                                .child(icon(Glyph::Close, MD, pal().light))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.message = None;
                                    cx.notify();
                                })),
                        ),
                ))
            })
    }
}
