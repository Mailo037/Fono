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
fn line() -> Div {
    div().h(px(1.)).w_full().flex_none().bg(rgb(BOUNDARY))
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
        .text_color(rgb(SOFT))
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
        .text_color(rgb(LIGHT))
        .hover(|s| s.bg(rgb(HOVER)))
        .active(|s| s.opacity(0.75))
}
fn square(id: impl Into<ElementId>) -> Stateful<Div> {
    button(id).size(px(BUTTON)).px_0()
}
fn loading_spinner() -> impl IntoElement {
    icon(Glyph::Spinner, TITLE, ACCENT).with_animation(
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
                window.paint_quad(fill(bounds, rgb(ACTIVE)).corner_radii(px(RAD)));
            });
        },
    )
    .absolute()
    .inset_0()
}

fn sound_rows<T>(
    items: &[T], tiles: bool, mut cell: impl FnMut(usize, &T) -> Stateful<Div>,
) -> Vec<Div> {
    let columns = if tiles { 3 } else { 1 };
    items.chunks(columns).enumerate().map(|(i, chunk)| {
        let mut line = row().gap(px(XXS)).flex_none();
        for (j, item) in chunk.iter().enumerate() {
            line = line.child(cell(i * columns + j, item));
        }
        for _ in chunk.len()..columns {
            line = line.child(div().flex_1());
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
fn meter(level: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let step = f32::from(bounds.size.width) / 18.;
            for i in 0..18 {
                let color = if (i as f32) >= level * 18. {
                    TRACK
                } else if i >= 16 {
                    HOT
                } else if i >= 13 {
                    WARN
                } else {
                    ACCENT
                };
                strip(
                    w,
                    f32::from(bounds.origin.x) + i as f32 * step,
                    f32::from(bounds.origin.y),
                    step - 1.6,
                    SM,
                    step / 2.,
                    color,
                );
            }
        },
    )
    .h(px(SM))
    .flex_1()
}
fn toggle(id: &'static str, on: bool) -> Stateful<Div> {
    row().id(id).h(px(ROW)).cursor_pointer().child(
        row()
            .w(px(SWITCH))
            .h(px(MD))
            .px(px(2.))
            .rounded_full()
            .bg(rgb(if on { ACCENT } else { TRACK }))
            .when(on, |s| s.justify_end())
            .child(
                div()
                    .size(px(SM))
                    .rounded_full()
                    .bg(rgb(if on { INK } else { TEXT })),
            ),
    )
}

impl Studio {
    fn bar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let panel_button = |id: &'static str, glyph, panel| {
            let selected = self.panel == Some(panel);
            center()
                .id(id)
                .w(px(CAPTION_BUTTON))
                .h_full()
                .cursor_pointer()
                .when(selected, |v| v.bg(rgb(TILE)))
                .hover(|v| v.bg(rgb(HOVER)))
                .child(icon(glyph, MD, if selected { ACCENT } else { LIGHT }))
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
                .hover(move |v| v.bg(rgb(if close { CLOSE_HOVER } else { HOVER })))
                .child(icon(glyph, TITLE, LIGHT))
        };
        row()
            .h(px(HEADER))
            .flex_none()
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .h_full()
                    .pl(px(SM))
                    .gap(px(XS))
                    .window_control_area(Area::Drag)
                    .child(icon(Glyph::Mark, MD, ACCENT))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Fono"))
                    .when(
                        !self.settings.direct
                            && self.settings.auto_discord
                            && self.engine.is_none(),
                        |v| v.child(label(t("Discord-Automatik", "Discord auto"))),
                    )
                    .when_some(self.engine.as_ref(), |v, engine| {
                        v.child(
                            row()
                                .gap(px(XXS))
                                .h(px(KEY))
                                .px(px(XS))
                                .rounded(px(RAD_SM))
                                .bg(rgb(ACTIVE))
                                .child(div().size(px(XXS)).rounded_full().bg(rgb(ACCENT)))
                                .child(
                                label(if engine.connecting() {
                                    t("Prüfe Mikrofon …", "Checking microphone …")
                                } else if engine.is_live() {
                                    if self.settings.direct {
                                        t("Live · Direkt", "Live · Direct")
                                    } else if self.auto.active() {
                                        "Live · Discord"
                                    } else {
                                        "Live"
                                    }
                                } else if engine.previewing_clip() {
                                    t("Vorhören", "Preview")
                                } else {
                                    t("Nur Kopfhörer", "Headphones only")
                                })
                                .text_size(px(TINY))
                                .text_color(rgb(ACCENT)),
                            ),
                        )
                    })
                    .when(self.settings.voice.any() && window.viewport_size().width >= px(WIDTH), |v| {
                        v.child(
                            row()
                                .gap(px(SMALL))
                                .h(px(KEY))
                                .px(px(XS))
                                .rounded(px(RAD_SM))
                                .bg(rgb(TILE))
                                .child(icon(Glyph::Sparkle, LABEL, LIGHT))
                                .child(label(t("Stimme", "Voice")).text_size(px(TINY)).text_color(rgb(LIGHT))),
                        )
                    }),
            )
            .child(panel_button("help", Glyph::Help, Panel::Help))
            .child(panel_button("info", Glyph::Info, Panel::Info))
            .child(
                center()
                    .id("language")
                    .w(px(CAPTION_BUTTON))
                    .h_full()
                    .cursor_pointer()
                    .hover(|v| v.bg(rgb(HOVER)))
                    .text_size(px(TINY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(SOFT))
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
            Gain::Echo => format!("{level} %"),
            Gain::EchoDuration => format!("{level} %"),
            _ => format!("{level} %"),
        };
        let fraction = level as f32 / max as f32;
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
                strip(w, x, y - TRACK_HEIGHT / 2., width, TRACK_HEIGHT, TRACK_HEIGHT / 2., TRACK);
                if fraction > 0. {
                    strip(w, x, y - TRACK_HEIGHT / 2., fraction * width, TRACK_HEIGHT, TRACK_HEIGHT / 2., LIGHT);
                }
                let r = SLIDER_KNOB / 2.;
                strip(w, x + fraction * width - r, y - r, SLIDER_KNOB, SLIDER_KNOB, r, TEXT);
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
                            s.drag = Some(Drag { gain, start, width });
                            s.adjust(e.position.x.into(), cx);
                            cx.stop_propagation();
                        }),
                    ),
            )
            .child(
                label(text)
                    .w(px(PERCENT))
                    .text_right()
                    .text_color(rgb(LIGHT)),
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
            .bg(rgb(TILE))
            .rounded(px(RAD))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(HOVER)))
            .child(div().truncate().child(text.to_owned()))
            .child(icon(Glyph::Down, TITLE, SOFT))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.stop_test();
                s.menu = Some(which);
                s.message = None;
                cx.notify();
            }))
    }

    fn mixer(&self, cx: &mut Context<Self>) -> Div {
        let device = |glyph, text: &'static str| {
            row()
                .gap(px(XS))
                .w(px(NAME))
                .flex_none()
                .child(icon(glyph, MD, LIGHT))
                .child(text)
        };
        let control = || row().w(px(CONTROL)).flex_none().gap(px(SM)).ml(px(SM));
        let mic = self.devices.mics.iter().find(|d| d.id == self.settings.mic);
        let phones = self
            .devices
            .phones
            .iter()
            .find(|d| d.id == self.settings.phones);
        let route = self.devices.route(&self.settings);
        let live = self.live();
        let setup = self.settings.direct && self.setup_needed && !live;
        let mix = center()
            .id("send")
            .gap(px(XXS))
            .cursor_pointer()
            .rounded(px(RAD))
            .font_weight(FontWeight::SEMIBOLD)
            .h(px(ROW))
            .w(px(96.))
            .bg(rgb(ACCENT))
            .text_color(rgb(INK))
            .hover(|b| b.bg(rgb(ACCENT_HOVER)))
            .text_size(px(LABEL))
            .child(icon(
                if live { Glyph::Stop } else { Glyph::Power },
                TITLE,
                INK,
            ))
            .child(if setup {
                if self.setting_up {
                    t("Warte …", "Wait …")
                } else {
                    t("Einrichten", "Set up")
                }
            } else if live {
                t("Mix stoppen", "Stop mix")
            } else {
                t("Mix starten", "Start mix")
            })
            .on_click(cx.listener(|s, _, _, cx| {
                if s.settings.direct && s.setup_needed && !s.live() {
                    s.setup_direct(cx);
                    return;
                }
                let start = !s.live();
                s.auto.manual(start);
                s.start(start, cx);
                s.settings.manual_live = s.live();
                s.settings.auto_paused =
                    !s.settings.direct && s.settings.auto_discord && s.auto.paused();
                s.save();
                cx.notify();
            }));
        col()
            .flex_none()
            .gap(px(XS))
            .p(px(SM))
            .child(
                row()
                    .child(device(
                        if self.muted { Glyph::Mute } else { Glyph::Mic },
                        t("Mikrofon", "Mic"),
                    ))
                    .child(self.select(
                        Choice::Mic,
                        mic.map(|d| d.short()).unwrap_or(t("Auswählen", "Choose")),
                        cx,
                    ))
                    .child(control().child(self.slider(Gain::Mic, cx).flex_1()).child(
                        toggle("mute", !self.muted).on_click(cx.listener(|s, _, _, cx| {
                            s.muted = !s.muted;
                            s.settings.muted = s.muted;
                            if let Some(engine) = &s.engine {
                                engine.controls.muted.store(s.muted, Relaxed);
                            }
                            s.save();
                            cx.notify();
                        })),
                    )),
            )
            .child(
                row()
                    .child(device(Glyph::Headphones, t("Mithören", "Monitor")))
                    .child(self.select(
                        Choice::Phones,
                        phones.map(|d| d.short()).unwrap_or(t("Auswählen", "Choose")),
                        cx,
                    ))
                    .child(
                        control()
                            .child(self.slider(Gain::Monitor, cx).flex_1())
                            .child(toggle("monitor", self.monitor).on_click(cx.listener(
                                |s, _, _, cx| {
                                    s.message = None;
                                    s.monitor = !s.monitor;
                                    if s.live() {
                                        s.apply_monitor();
                                    } else {
                                        s.start(false, cx);
                                    }
                                    s.settings.monitor = s.monitor;
                                    s.save();
                                    cx.notify();
                                },
                            ))),
                    ),
            )
            .child(
                row()
                    .child(device(Glyph::Cable, "Discord"))
                    .child(self.select(
                        Choice::Cable,
                        if self.settings.direct {
                            mic.map(|d| d.short()).unwrap_or(t("Wie Mikrofon", "Same as mic"))
                        } else {
                            route
                                .map(|r| r.capture_name())
                                .unwrap_or(t("Kabel fehlt", "Cable missing"))
                        },
                        cx,
                    ))
                    .child(control().child(meter(self.meter)).child(mix)),
            )
    }

    fn layout_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let market = self.tab == Tab::Market;
        let tiles = if market { self.settings.market_tiles } else { self.settings.board_tiles };
        square("layout")
            .bg(rgb(TILE))
            .child(icon(if tiles { Glyph::List } else { Glyph::Board }, MD, LIGHT))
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
        row()
            .id(("pad", id))
            .relative()
            .when_some(progress, |v, p| v.child(playback_fill(p)))
            .flex_1()
            .min_w_0()
            .gap(px(XS))
            .h(px(PAD_HEIGHT))
            .px(px(XS))
            .rounded(px(RAD))
            .bg(rgb(TILE))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(HOVER)))
            .active(|s| s.opacity(0.83))
            .child(
                center()
                    .flex_none()
                    .size(px(KEY))
                    .rounded(px(RAD_SM))
                    .bg(rgb(BASE))
                    .text_color(rgb(LIGHT))
                    .text_size(px(TINY))
                    .map(|v| {
                        if self.loading == Some(id) {
                            v.child(loading_spinner())
                        } else if index < 9 {
                            v.child((index + 1).to_string())
                        } else {
                            v.child(icon(Glyph::File, TITLE, LIGHT))
                        }
                    }),
            )
            .child(
                col().flex_1().min_w_0()
                    .child(div().truncate().child(pad.title().to_string()))
                    .when_some(self.bindings.get(&id), |v, key| {
                        v.child(label(key.label()).text_size(px(TINY)).truncate())
                    }),
            )
            .when(active, |v| v.child(icon(Glyph::Stop, BODY, ACCENT)))
            .child(
                square(("options", id)).rounded(px(RAD_SM))
                    .child(t("•••", "•••"))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        cx.stop_propagation();
                        s.open_clip(id, ClipAction::Options, cx);
                    })),
            )
            .on_mouse_down(MouseButton::Right, cx.listener(move |s, _, _, cx| {
                cx.stop_propagation();
                s.open_clip(id, ClipAction::Options, cx);
            }))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.trigger(id, cx);
            }))
    }

    fn tab(&self, which: Tab, glyph: Glyph, text: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = self.tab == which;
        button(match which {
            Tab::Board => "tab-board",
            Tab::Voice => "tab-voice",
            Tab::Market => "tab-market",
        })
        .text_size(px(BODY))
        .when(on, |b| {
            b.bg(rgb(TILE))
                .text_color(rgb(TEXT))
                .font_weight(FontWeight::SEMIBOLD)
        })
        .child(icon(glyph, MD, if on { ACCENT } else { SOFT }))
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

    fn effect(
        &self,
        ids: (&'static str, &'static str),
        glyph: Glyph,
        name: &'static str,
        hint: &'static str,
        on: bool,
        gain: Option<Gain>,
        flip: fn(&mut crate::routing::Voice),
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        row()
            .id(ids.0)
            .flex_none()
            .gap(px(SM))
            .h(px(EFFECT))
            .px(px(XS))
            .rounded(px(RAD))
            .bg(rgb(TILE))
            .child(
                center()
                    .flex_none()
                    .size(px(BADGE))
                    .rounded(px(RAD_SM))
                    .bg(rgb(if on { ACTIVE } else { BASE }))
                    .child(icon(glyph, MD, if on { ACCENT } else { SOFT })),
            )
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(name))
                    .child(label(hint).truncate()),
            )
            .when_some(gain, |r, g| {
                r.child(
                    self.slider(g, cx)
                        .w(px(EFFECT_SLIDER))
                        .flex_none()
                        .when(!on, |s| s.opacity(0.4)),
                )
            })
            .child(toggle(ids.1, on).on_click(cx.listener(move |s, _, _, cx| {
                s.toggle_effect(flip, cx);
            })))
    }

    fn voice(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let v = self.settings.voice;
        let preset = |id: &'static str, glyph, name: &'static str| {
            button(id).child(icon(glyph, TITLE, SOFT)).child(name)
        };
        col()
            .id("voice")
            .overflow_y_scroll()
            .flex_1()
            .min_h_0()
            .gap(px(XXS))
            .child(
                row().flex_none().gap(px(XS)).h(px(ROW))
                    .child(label(t("Presets", "Presets")))
                    .child(preset("voice-natural", Glyph::Natural, t("Natürlich", "Natural"))
                        .on_click(cx.listener(|s, _, _, cx| s.voice_preset(0, false, false, false, cx))))
                    .child(preset("voice-deep", Glyph::Deep, t("Tief", "Deep"))
                        .on_click(cx.listener(|s, _, _, cx| s.voice_preset(-5, true, true, true, cx))))
                    .child(preset("voice-high", Glyph::High, t("Hoch", "High"))
                        .on_click(cx.listener(|s, _, _, cx| s.voice_preset(5, true, true, true, cx))))
                    .child(preset("voice-robot", Glyph::Robot, t("Roboter", "Robot"))
                        .on_click(cx.listener(|s, _, _, cx| s.voice_preset(7, false, false, true, cx))))
                    .child(button("voice-reset")
                        .child(icon(Glyph::Reload, TITLE, SOFT))
                        .child(t("Zurücksetzen", "Reset"))
                        .on_click(cx.listener(|s, _, _, cx| s.reset_voice_preset(cx)))),
            )
            .child(self.effect(
                ("fx-denoise", "fx-denoise-on"),
                Glyph::Sparkle,
                t("Rauschunterdrückung", "Noise suppression"),
                t("Filtert Lüfter, Tippen und Rauschen heraus", "Removes fans, typing and hiss"),
                v.denoise,
                Some(Gain::Denoise),
                |v| v.denoise = !v.denoise,
                cx,
            ))
            .child(self.effect(
                ("fx-pitch", "fx-pitch-on"),
                Glyph::Voice,
                t("Stimme / Pitch", "Voice / Pitch"),
                t("Tonhöhe in Halbtonschritten ändern", "Change pitch in semitones"),
                v.pitch != 0,
                Some(Gain::Pitch),
                |v| v.pitch = if v.pitch == 0 { 4 } else { 0 },
                cx,
            ))
            .child(self.effect(
                ("fx-gate", "fx-gate-on"),
                Glyph::Gate,
                "Noise Gate",
                t("Stumm, solange du nicht sprichst", "Silent while you are not talking"),
                v.gate,
                Some(Gain::Gate),
                |v| v.gate = !v.gate,
                cx,
            ))
            .child(self.effect(
                ("fx-echo", "fx-echo-on"),
                Glyph::Voice,
                t("Hall-Stärke", "Reverb strength"),
                t("Stärke des räumlichen Nachhalls", "Strength of the room reverb"),
                v.echo,
                Some(Gain::Echo),
                |v| v.echo = !v.echo,
                cx,
            ))
            .child(self.effect(
                ("fx-echo-duration", "fx-echo-duration-on"),
                Glyph::Voice,
                t("Echo-Dauer", "Echo duration"),
                t("Zeit zwischen den Wiederholungen", "Time between repetitions"),
                v.echo,
                Some(Gain::EchoDuration),
                |v| v.echo = !v.echo,
                cx,
            ))
            .child(self.effect(
                ("fx-comp", "fx-comp-on"),
                Glyph::Compress,
                t("Kompressor", "Compressor"),
                t("Leise lauter, laut leiser", "Quiet louder, loud quieter"),
                v.compress,
                Some(Gain::Compress),
                |v| v.compress = !v.compress,
                cx,
            ))
            .child(self.effect(
                ("fx-hp", "fx-hp-on"),
                Glyph::Filter,
                t("Brummfilter", "Hum filter"),
                t("Entfernt tiefes Brummen und Rumpeln", "Removes low hum and rumble"),
                v.highpass,
                None,
                |v| v.highpass = !v.highpass,
                cx,
            ))
    }

    fn market_view(&self, cx: &mut Context<Self>) -> Div {
        let m = &self.market;
        let caret = || div().flex_none().w(px(1.5)).h(px(MD)).bg(rgb(ACCENT));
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
            .bg(rgb(TILE))
            .child(input)
            .on_click(cx.listener(|s, _, window, cx| {
                window.focus(&s.focus, cx);
            }))
            .child(icon(Glyph::Search, MD, SOFT))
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
                                    .text_color(rgb(SOFT))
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
                        .child(icon(Glyph::Close, BODY, SOFT))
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
        list = list.children(sound_rows(&results, tiles, |i, &sound| {
            let playing = self.previewing(&sound.audio);
            let waiting = playing && matches!(m.preview, Some((_, None)));
            let saving = m.saving.contains(&sound.audio);
            let added = on_board(&self.settings, sound);
            let (play, add) = (sound.clone(), sound.clone());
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
                .bg(rgb(TILE))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(HOVER)))
                .active(|s| s.opacity(0.83))
                .child(
                    center()
                        .flex_none()
                        .size(px(KEY))
                        .rounded(px(RAD_SM))
                        .bg(rgb(BASE))
                        .map(|v| {
                            if waiting {
                                v.child(loading_spinner())
                            } else if playing {
                                v.child(icon(Glyph::Stop, LABEL, ACCENT))
                            } else {
                                v.child(icon(Glyph::Play, LABEL, LIGHT))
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
                        .bg(rgb(BASE))
                        .when(tiles, |b| b.size(px(BUTTON)).px_0())
                        .map(|b| {
                            if saving {
                                b.child(loading_spinner())
                            } else {
                                b.child(icon(if added { Glyph::Check } else { Glyph::Plus }, TITLE, ACCENT))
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
                    .child(button("retry").bg(rgb(TILE))
                        .child(icon(Glyph::Reload, MD, LIGHT))
                        .child(t("Nochmal", "Retry"))
                        .on_click(cx.listener(|s, _, _, cx| s.retry_search(cx)))));
            }
            if more {
                list = list.child(center().flex_none().p(px(XS)).child(
                    button("more").bg(rgb(TILE))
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
                    .child(button("filters").h(px(ROW)).bg(rgb(TILE))
                        .when(active, |b| b.bg(rgb(ACTIVE)).text_color(rgb(ACCENT)))
                        .child(icon(Glyph::Sliders, MD, if active { ACCENT } else { LIGHT }))
                        .child(t("Filter", "Filters"))
                        .when_some(filters.source, |b, source| b.child(source.name()))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.panel = Some(Panel::Filters(s.market.filters));
                            cx.notify();
                        }))),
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
            .bg(rgb(FIELD))
            .rounded(px(RAD))
            .w(px(DIALOG_WIDTH))
            .p(px(SM))
            .gap(px(XS))
            .child(row().gap(px(XS))
                .child(title(heading.to_string()).flex_1().min_w_0().truncate())
                .child(square("close-clip")
                    .child(icon(Glyph::Close, MD, TEXT))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.editor = None;
                        s.message = None;
                        cx.notify();
                    }))));
        let back = button("back")
            .bg(rgb(TILE))
            .child(t("Abbrechen", "Cancel"))
            .on_click(cx.listener(move |s, _, _, cx| s.open_clip(id, ClipAction::Options, cx)));
        match action {
            ClipAction::Options => {
                let option = |name: &'static str, glyph, heading: String, hint: &'static str, next, cx: &mut Context<Self>| {
                    let delete = next == ClipAction::Delete;
                    button(name)
                        .h(px(ACTION_HEIGHT))
                        .rounded(px(RAD_SM))
                        .bg(rgb(TILE))
                        .px(px(SM))
                        .gap(px(SM))
                        .child(icon(glyph, MD, if delete { DANGER } else { LIGHT }))
                        .child(col().flex_1().min_w_0().gap(px(SMALL))
                            .child(div().text_size(px(BODY)).text_color(rgb(if delete { DANGER } else { TEXT }))
                                .font_weight(FontWeight::SEMIBOLD).child(heading))
                            .child(label(hint)))
                        .child(icon(Glyph::Next, MD, SOFT))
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
                    .child(center().bg(rgb(TILE)).rounded(px(RAD_SM)).gap(px(XS))
                        .h(px(ACTION_HEIGHT))
                        .child(icon(Glyph::Keyboard, MD, ACCENT))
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
                            .bg(rgb(ACTIVE)).text_color(rgb(ACCENT))
                            .child(t("Speichern", "Save"))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.bind(id, Some(key));
                                cx.notify();
                            })))));

            }
            ClipAction::Remove | ClipAction::Delete => {
                let delete = action == ClipAction::Delete;
                let color = if delete { DANGER } else { LIGHT };
                panel = panel
                    .when(pad.file.is_none(), |v| v.child(label(pad.title().to_string())))
                    .when_some(pad.file.as_ref(), |v, path| {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        v.child(div().truncate().text_color(rgb(LIGHT)).child(name.into_owned()))
                    })
                    .child(row().justify_end().gap(px(XS))
                        .child(back)
                        .child(button("confirm-action").bg(rgb(TILE)).text_color(rgb(color))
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
            .child(div().id("clip-scrim").absolute().inset_0().bg(rgba(SCRIM))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.editor = None;
                    s.message = None;
                    cx.notify();
                })))
            .child(panel)
    }

    fn board(&self, cx: &mut Context<Self>) -> Div {
        let grid = col()
            .id("clips")
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .gap(px(XXS))
            .flex_1()
            .min_h_0()
            .children(sound_rows(&self.pads, self.settings.board_tiles, |i, pad| {
                self.pad(pad, i, cx)
            }))
            .when(!self.settings.hidden_cues.is_empty(), |c| {
                c.child(center().flex_none().child(button("restore-cues")
                    .bg(rgb(TILE))
                    .child(icon(Glyph::Reload, TITLE, ACCENT))
                    .child(t("Standardsounds wiederherstellen", "Restore default sounds"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.settings.hidden_cues.clear();
                        Pad::add_cues(&mut s.pads, &mut s.next_id, &s.settings);
                        s.scroll.scroll_to_bottom();
                        s.save();
                        cx.notify();
                    }))))
            });
        let voice_on = self.settings.voice.any();
        let outdated = self.settings.direct
            && self
                .engine
                .as_ref()
                .is_some_and(Engine::effect_outdated);
        col()
            .flex_1()
            .min_h_0()
            .px(px(SM))
            .pb(px(SM))
            .pt(px(XS))
            .gap(px(XS))
            .child(
                row()
                    .justify_between()
                    .flex_none()
                    .child(
                        row()
                            .gap(px(SMALL))
                            .child(self.tab(Tab::Board, Glyph::Board, "Soundboard", cx))
                            .child(self.tab(Tab::Voice, Glyph::Voice, t("Stimme", "Voice"), cx).when(
                                voice_on,
                                |b| b.child(div().size(px(XXS)).rounded_full().bg(rgb(ACCENT))),
                            ))
                            .child(self.tab(Tab::Market, Glyph::Market, t("Marktplatz", "Market"), cx)),
                    )
                    .when(self.tab == Tab::Market, |r| {
                        r.child(
                            row().gap(px(SMALL))
                                .child(self.layout_button(cx))
                                .child(button("paste-link")
                                .bg(rgb(TILE))
                                .child(icon(Glyph::Link, TITLE, ACCENT))
                                .child(t("Link einfügen", "Paste link"))
                                .on_click(cx.listener(|s, _, _, cx| s.paste_link(cx)))),
                        )
                    })
                    .when(self.tab == Tab::Board, |r| {
                        r.child(
                            row()
                                .gap(px(XS))
                                .child(button("playback-settings")
                                    .bg(rgb(TILE))
                                    .child(t("Abspielen", "Playback"))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.panel = Some(Panel::Playback);
                                        cx.notify();
                                    })))
                                .child(self.layout_button(cx))
                                .child(
                                    button("add")
                                        .bg(rgb(TILE))
                                        .child(icon(Glyph::Plus, TITLE, ACCENT))
                                        .child(if self.importing { t("Lädt …", "Loading …") } else { "Clip" })
                                        .on_click(cx.listener(|s, _, _, cx| s.import(cx))),
                                ),
                        )
                    }),
            )
            .when_some(self.update.as_ref(), |c, update| {
                c.child(row().flex_none().gap(px(XS)).px(px(XS)).py(px(SMALL))
                    .rounded(px(RAD)).bg(rgb(ACTIVE))
                    .child(icon(Glyph::Download, MD, ACCENT))
                    .child(div().flex_1().text_size(px(LABEL))
                        .child(format!("Fono {} {}", update.version, t("ist bereit", "is ready"))))
                    .child(button("install-update").bg(rgb(TILE))
                        .child(t("Installieren und neu starten", "Install and restart"))
                        .on_click(cx.listener(|s, _, _, cx| s.install_update(cx))))
                    .child(square("later")
                        .child(icon(Glyph::Close, MD, LIGHT))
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
                        .bg(rgb(ACTIVE))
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
                                .bg(rgb(ACCENT))
                                .text_color(rgb(INK))
                                .font_weight(FontWeight::SEMIBOLD)
                                .hover(|b| b.bg(rgb(ACCENT_HOVER)))
                                .active(|b| b.opacity(0.75))
                                .child(if self.setting_up { t("Warte …", "Wait …") } else { t("Aktualisieren", "Update") })
                                .on_click(cx.listener(|s, _, _, cx| s.setup_direct(cx))),
                        ),
                )
            })
            .map(|c| match self.tab {
                Tab::Board => c.child(fade("board", grid)).child(
                    row()
                        .flex_none()
                        .gap(px(SM))
                        .child(icon(Glyph::Speaker, MD, SOFT))
                        .child(self.slider(Gain::Board, cx).flex_1())
                        .child(button("stop")
                            .bg(rgb(TILE))
                            .child(icon(Glyph::Stop, BODY, LIGHT))
                            .child(t("Alle stoppen", "Stop all"))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.stop_clips();
                                cx.notify();
                            }))),
                ),
                Tab::Voice => c.child(fade("voice", self.voice(cx))),
                Tab::Market => c.child(fade("market", self.market_view(cx))),
            })
    }

    fn filter_panel(&self, draft: Filters, cx: &mut Context<Self>) -> Div {
        let source_button = |id: &'static str, text: &'static str, selected: bool, next: Filters| {
            button(id)
                .flex_1().h(px(ROW)).px(px(SM)).rounded(px(RAD_SM))
                .bg(rgb(if selected { ACTIVE } else { TILE }))
                .text_color(if selected { rgb(ACCENT) } else { rgb(LIGHT) })
                .child(text)
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.panel = Some(Panel::Filters(next));
                    cx.notify();
                }))
        };
        let option = |id: &'static str, text: &'static str, on: bool, next: Filters| {
            button(id).justify_between().w_full().h(px(ROW)).px(px(SM))
                .rounded(px(0.)).bg(rgb(TILE))
                .text_color(rgb(if on { ACCENT } else { LIGHT }))
                .child(text)
                .child(if on { t("An", "On") } else { t("Aus", "Off") })
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.panel = Some(Panel::Filters(next));
                    cx.notify();
                }))
        };
        col().gap(px(SM))
            .child(row().gap(px(SMALL)).px(px(XXS))
                .child(source_button("filter-all-sources", t("Alle", "All"), draft.source.is_none(), Filters { source: None, ..draft }))
                .child(source_button("filter-uwupad", "uwupad", draft.source == Some(Source::Uwupad), Filters { source: Some(Source::Uwupad), ..draft }))
                .child(source_button("filter-myinstants", "myinstants", draft.source == Some(Source::Myinstants), Filters { source: Some(Source::Myinstants), ..draft })))
            .child(col().gap(px(0.)).bg(rgb(FIELD)).rounded(px(RAD)).p(px(XXS))
                .child(option("title-only", t("Alle Suchwörter im Titel", "All search terms in title"), draft.title, Filters { title: !draft.title, ..draft }).rounded_t(px(RAD)))
                .child(option("hide-added", t("Sounds im Board ausblenden", "Hide sounds on board"), draft.hide_added, Filters { hide_added: !draft.hide_added, ..draft }))
                .child(option("alphabetical", t("Alphabetisch sortieren", "Sort A–Z"), draft.alphabetical, Filters { alphabetical: !draft.alphabetical, ..draft }).rounded_b(px(RAD))))
            .child(row().justify_between()
                .child(button("reset-filters").child(t("Zurücksetzen", "Reset"))
                    .on_click(cx.listener(|s, _, _, cx| { s.panel = Some(Panel::Filters(Filters::default())); cx.notify(); })))
                .child(button("apply-filters").bg(rgb(ACCENT)).text_color(rgb(INK))
                    .child(t("Anwenden", "Apply"))
                    .on_click(cx.listener(move |s, _, _, cx| s.apply_filters(draft, cx)))))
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
                    .rounded(px(RAD_SM)).bg(rgb(if self.settings.playback == mode { ACTIVE } else { TILE }))
                    .text_color(rgb(if self.settings.playback == mode { ACCENT } else { LIGHT }))
                    .child(text)
                    .when(self.settings.playback == mode, |v| v.child(icon(Glyph::Check, MD, ACCENT)))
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
        let test = button("test-device").bg(rgb(TILE)).text_color(rgb(TEXT));
        let mut body = col().id("guide-body").gap(px(XS))
            .max_h(window.viewport_size().height - px(HEADER + BUTTON + SM * 5.))
            .overflow_y_scroll()
            .child(row().justify_between().flex_none()
                .child(title(heading))
                .child(button("skip-guide").child(t("Überspringen", "Skip"))
                    .on_click(cx.listener(|s, _, _, cx| { s.close_panel(); cx.notify(); }))))
            .child(label(hint).text_color(rgb(LIGHT)).flex_none())
            .child(row().flex_none().id("guide-selector").child(self.select(choice, name, cx)));
        if phones {
            body = body.child(test.child(t("Ping abspielen", "Play ping"))
                .on_click(cx.listener(|s, _, _, cx| { s.test_output(); cx.notify(); })))
                .child(label(t("Kein Ton? Prüfe das Gerät und die Soundboard-Lautstärke.",
                    "No sound? Check the device and soundboard volume.")).flex_none())
                .child(button("next").bg(rgb(ACTIVE)).text_color(rgb(ACCENT))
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
                    .child(button("next").bg(rgb(ACTIVE)).text_color(rgb(ACCENT))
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
            .child(label(hint).text_color(rgb(LIGHT)).flex_none())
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
                .child(button("chat").bg(rgb(TILE)).child(t("Anleitung", "Instructions"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.close_panel();
                        s.panel = Some(Panel::Help);
                        cx.notify();
                    })))
                .child(button("finish").bg(rgb(ACTIVE)).text_color(rgb(ACCENT))
                    .child(t("Zum Soundboard", "Soundboard"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.close_panel();
                        s.tab = Tab::Board;
                        cx.notify();
                    }))))
    }

    fn cable_download(&self, cx: &mut Context<Self>) -> impl IntoElement {
        button("get-cable").bg(rgb(TILE))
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
            .when(selected, |s| s.bg(rgb(ACTIVE)))
            .hover(|s| s.bg(rgb(HOVER)))
            .child(
                col()
                    .gap(px(SMALL))
                    .min_w_0()
                    .child(div().child(name))
                    .when(!subtitle.is_empty(), |v| {
                        v.child(label(subtitle).text_color(rgb(LIGHT)))
                    }),
            )
            .when(selected, |v| v.child(icon(Glyph::Check, MD, ACCENT)))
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
                        .child(label(text).text_color(rgb(LIGHT)))
                };
                let steps = col().id("help-steps")
                    .max_h(window.viewport_size().height - px(HEADER + BUTTON + SM * 5.))
                    .overflow_y_scroll().gap(px(SM))
                    .child(button("guide").bg(rgb(ACTIVE)).text_color(rgb(ACCENT))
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
                        .child(button("apo").bg(rgb(TILE))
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
                        .child(label(name).text_color(rgb(LIGHT)))
                        .child(div().text_color(rgb(TEXT)).child(value))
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
                    .child(col().rounded(px(RAD)).bg(rgb(TILE))
                        .child(detail(t("Version", "Version"), env!("CARGO_PKG_VERSION")))
                        .child(detail(t("Build", "Build"), if cfg!(debug_assertions) {
                            t("Entwicklung", "Development")
                        } else { t("Release", "Release") }))
                        .child(detail(t("Audioweg", "Audio route"), if self.settings.direct {
                            t("Direkt über Mikrofon", "Direct via mic")
                        } else { t("Virtuelles Kabel", "Virtual cable") })))
                    .when_some(status, |v, text| v.child(label(text).text_color(rgb(LIGHT))))
                    .child(button("check-updates").bg(rgb(TILE))
                        .child(icon(Glyph::Reload, TITLE, if checking { SOFT } else { ACCENT }))
                        .child(if checking {
                            t("Suche nach Updates …", "Checking for updates …")
                        } else {
                            t("Nach Updates suchen", "Check for updates")
                        })
                        .when(!checking, |b| b.on_click(cx.listener(|s, _, _, cx| s.check_updates(cx)))))
                    .when(!checking && self.update.is_some(), |v| v.child(
                        button("info-install").bg(rgb(ACTIVE)).text_color(rgb(ACCENT))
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
            .child(div().id("panel-backdrop").absolute().inset_0().bg(rgba(SCRIM))
                .on_click(cx.listener(close)))
            .child(col().occlude().bg(rgb(FIELD)).rounded(px(RAD))
                .w(px(DIALOG_WIDTH)).p(px(SM)).gap(px(SM))
                .child(row().gap(px(XS))
                    .child(icon(glyph, MD, ACCENT))
                    .child(title(heading).flex_1())
                    .child(square("close-panel").child(icon(Glyph::Close, MD, LIGHT))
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
                    .bg(rgba(SCRIM))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.menu = None;
                        cx.notify();
                    })),
            )
            .child(
                col()
                    .occlude()
                    .bg(rgb(FIELD))
                    .rounded(px(RAD))
                    .w(px(DIALOG_WIDTH))
                    .p(px(SM))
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
                                            .child(icon(Glyph::Reload, MD, LIGHT))
                                            .on_click(cx.listener(|s, _, _, cx| {
                                                s.refresh();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        square("cancel")
                                            .child(icon(Glyph::Close, MD, TEXT))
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
        col()
            .relative()
            .track_focus(&self.focus)
            .size_full()
            .bg(rgb(BASE))
            .text_color(rgb(TEXT))
            .font_family(FONT)
            .text_size(px(BODY))
            .line_height(relative(1.25))
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button == Some(MouseButton::Left) {
                    s.adjust(e.position.x.into(), cx);
                } else {
                    s.end_drag();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| s.end_drag()))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, _| s.end_drag()))
            .child(self.bar(window, cx))
            .child(self.mixer(cx))
            .child(line())
            .child(self.board(cx))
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
                        .bg(rgba(SCRIM))
                        .child(
                            col()
                                .items_center()
                                .gap(px(XS))
                                .p(px(LG))
                                .rounded(px(RAD))
                                .bg(rgb(FIELD))
                                .child(icon(Glyph::Download, LG, ACCENT))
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
                        .bg(rgb(HOVER))
                        .gap(px(XS))
                        .child(div().flex_1().min_w_0().text_size(px(LABEL)).child(msg))
                        .child(
                            square("dismiss")
                                .child(icon(Glyph::Close, MD, LIGHT))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.message = None;
                                    cx.notify();
                                })),
                        ),
                ))
            })
    }
}
