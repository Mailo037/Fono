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
        let control = |glyph, area| {
            center()
                .w(px(CAPTION_BUTTON))
                    .rounded(px(RAD))
                .h_full()
                .window_control_area(area)
                .hover(|v| v.bg(rgb(HOVER)))
                .child(icon(glyph, TITLE, LIGHT))
        };
        row()
            .h(px(HEADER))
            .flex_none()
            .child(
                row()
                    .flex_1()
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
                    .when(self.settings.voice.any(), |v| {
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
            .child(
                center()
                    .id("language")
                    .w(px(CAPTION_BUTTON))
                    .rounded(px(RAD))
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
            .child(control(Glyph::Min, Area::Min))
            .child(control(
                if window.is_maximized() {
                    Glyph::Restore
                } else {
                    Glyph::Max
                },
                Area::Max,
            ))
            .child(control(Glyph::Close, Area::Close))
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
        };
        let text = match gain {
            Gain::Gate => format!("{} dB", crate::voice::gate_db(level)),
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
                                .map(|r| r.capture.name.split(" (").next().unwrap_or(&r.label))
                                .unwrap_or(t("Kabel fehlt", "Cable missing"))
                        },
                        cx,
                    ))
                    .child(control().child(meter(self.meter)).child(mix)),
            )
    }

    fn pad(&self, pad: &Pad, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let id = pad.id;
        let active = self.playing(id);
        row()
            .id(("pad", id))
            .flex_1()
            .min_w_0()
            .gap(px(XS))
            .h(px(PAD_HEIGHT))
            .px(px(XS))
            .rounded(px(RAD))
            .bg(rgb(if active { ACTIVE } else { TILE }))
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(if active { ACTIVE } else { HOVER })))
            .active(|s| s.opacity(0.83))
            .child(
                center()
                    .flex_none()
                    .size(px(KEY))
                    .rounded(px(RAD_SM))
                    .bg(rgb(BASE))
                    .text_color(rgb(LIGHT))
                    .text_size(px(TINY))
                    .when(index < 9, |v| v.child((index + 1).to_string()))
                    .when(index >= 9, |v| v.child(icon(Glyph::File, TITLE, LIGHT))),
            )
            .child(
                col().flex_1().min_w_0()
                    .child(div().truncate().child(if self.loading == Some(id) {
                        t("Lädt …", "Loading …").to_string()
                    } else {
                        pad.title().to_string()
                    }))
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
        col()
            .id("voice")
            .overflow_y_scroll()
            .flex_1()
            .min_h_0()
            .gap(px(XXS))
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
        let source = |which: Source, cx: &mut Context<Self>| {
            let on = m.source == which;
            button(which.name())
                .h(px(ROW))
                .when(on, |b| b.bg(rgb(TILE)).text_color(rgb(TEXT)))
                .child(which.name())
                .on_click(cx.listener(move |s, _, _, cx| s.set_source(which, cx)))
        };
        let mut list = col()
            .id("sounds")
            .overflow_y_scroll()
            .track_scroll(&m.scroll)
            .gap(px(XXS))
            .flex_1()
            .min_h_0();
        for (i, sound) in m.sounds.iter().enumerate() {
            let playing = self.previewing(&sound.audio);
            let waiting = playing && matches!(m.preview, Some((_, None)));
            let saving = m.saving.contains(&sound.audio);
            let added = self.settings.downloads.get(&sound.audio)
                .is_some_and(|path| self.settings.files.contains(path));
            let (play, add) = (sound.clone(), sound.clone());
            list = list.child(
                row()
                    .id(("sound", i))
                    .flex_none()
                    .gap(px(XS))
                    .h(px(PAD_HEIGHT))
                    .pl(px(XS))
                    .pr(px(XXS))
                    .rounded(px(RAD))
                    .bg(rgb(if playing { ACTIVE } else { TILE }))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(if playing { ACTIVE } else { HOVER })))
                    .active(|s| s.opacity(0.83))
                    .child(
                        center()
                            .flex_none()
                            .size(px(KEY))
                            .rounded(px(RAD_SM))
                            .bg(rgb(BASE))
                            .child(icon(
                                if playing && !waiting { Glyph::Stop } else { Glyph::Play },
                                LABEL,
                                if playing { ACCENT } else { LIGHT },
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(if waiting {
                                t("Lädt …", "Loading …").to_string()
                            } else {
                                sound.title.clone()
                            }),
                    )
                    .child(
                        button(("add-sound", i)).rounded(px(RAD_SM))
                            .bg(rgb(BASE))
                            .map(|b| {
                                if saving {
                                    b.child(t("Lädt …", "Loading …"))
                                } else if added {
                                    b.child(icon(Glyph::Check, TITLE, ACCENT))
                                        .child(t("Im Board", "On board"))
                                } else {
                                    b.child(icon(Glyph::Plus, TITLE, ACCENT))
                                        .child(t("Hinzufügen", "Add"))
                                }
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                cx.stop_propagation();
                                s.add_sound(add.clone(), cx);
                            })),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| s.preview(play.clone(), cx))),
            );
        }
        let footer = if m.loading {
            Some(center().p(px(SM)).child(label(t("Lädt …", "Loading …"))))
        } else if let Some(error) = &m.error {
            Some(
                col()
                    .items_center()
                    .gap(px(XS))
                    .p(px(SM))
                    .child(label(error.clone()))
                    .child(
                        button("retry")
                            .bg(rgb(TILE))
                            .child(icon(Glyph::Reload, MD, LIGHT))
                            .child(t("Nochmal", "Retry"))
                            .on_click(cx.listener(|s, _, _, cx| {
                                let reset = s.market.sounds.is_empty();
                                if !reset {
                                    s.market.page -= 1;
                                }
                                s.search(reset, cx);
                            })),
                    ),
            )
        } else if m.sounds.is_empty() {
            Some(center().p(px(SM)).child(label(t("Nichts gefunden.", "Nothing found."))))
        } else if m.more {
            Some(
                center().p(px(XS)).child(
                    button("more")
                        .bg(rgb(TILE))
                        .child(t("Mehr laden", "Load more"))
                        .on_click(cx.listener(|s, _, _, cx| s.search(false, cx))),
                ),
            )
        } else {
            None
        };
        if let Some(footer) = footer {
            list = list.child(footer.flex_none());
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
                    .child(source(Source::Uwupad, cx))
                    .child(source(Source::Myinstants, cx)),
            )
            .child(list)
    }

    fn clip_options(&self, pad: &Pad, action: ClipAction, cx: &mut Context<Self>) -> Div {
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
                panel = panel.child(option("assign", Glyph::Keyboard, heading, hint, ClipAction::Record, cx));
                if pad.file.is_some() {
                    panel = panel.child(option("remove", Glyph::Remove,
                        t("Vom Soundboard entfernen", "Remove from soundboard").into(),
                        t("Die Datei bleibt auf deinem PC.", "The file stays on your PC."),
                        ClipAction::Remove, cx));
                    if pad.deletable() {
                        panel = panel.child(option("confirm-delete", Glyph::Trash,
                            t("Datei löschen", "Delete file").into(),
                            t("Entfernt den Sound und löscht die Datei.", "Remove the sound and delete its file."),
                            ClipAction::Delete, cx));
                    }
                }
            }
            ClipAction::Record => {
                panel = panel
                    .child(center().bg(rgb(TILE)).rounded(px(RAD_SM)).gap(px(XS))
                        .h(px(ACTION_HEIGHT))
                        .child(icon(Glyph::Keyboard, MD, LIGHT))
                        .child(title(t("Jetzt Kürzel drücken", "Press a shortcut now"))))
                    .child(t("Drücke F1 bis F11, zum Beispiel F8.", "Press F1 to F11, for example F8."))
                    .child(label(t("Oder halte Strg + Umschalt oder Strg + Alt und drücke einen Buchstaben (A–Z) oder eine Ziffer (0–9).",
                                   "Or hold Ctrl + Shift or Ctrl + Alt and press a letter (A–Z) or digit (0–9).")))
                    .child(row().justify_end().gap(px(XS))
                        .when(shortcut.is_some(), |v| v.child(button("unbind")
                            .child(t("Kürzel entfernen", "Remove shortcut"))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.bind(id, None);
                                cx.notify();
                            }))))
                        .child(back));
            }
            ClipAction::Remove | ClipAction::Delete => {
                let delete = action == ClipAction::Delete;
                let color = if delete { DANGER } else { LIGHT };
                panel = panel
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
        let mut grid = col()
            .id("clips")
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .gap(px(XXS))
            .flex_1()
            .min_h_0();
        for (i, chunk) in self.pads.chunks(3).enumerate() {
            let mut r = row().gap(px(XXS)).flex_none();
            for (j, pad) in chunk.iter().enumerate() {
                r = r.child(self.pad(pad, i * 3 + j, cx));
            }
            for _ in chunk.len()..3 {
                r = r.child(div().flex_1());
            }
            grid = grid.child(r);
        }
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
                            button("paste-link")
                                .bg(rgb(TILE))
                                .child(icon(Glyph::Link, TITLE, ACCENT))
                                .child(t("Link einfügen", "Paste link"))
                                .on_click(cx.listener(|s, _, _, cx| s.paste_link(cx))),
                        )
                    })
                    .when(self.tab == Tab::Board, |r| {
                        r.child(
                            row()
                                .gap(px(SMALL))
                                .child(
                                    row()
                                        .gap(px(XXS))
                                        .child(icon(Glyph::Speaker, MD, SOFT))
                                        .child(self.slider(Gain::Board, cx).w(px(BOARD_SLIDER))),
                                )
                                .child(
                                    square("stop")
                                        .child(icon(Glyph::Stop, BODY, LIGHT))
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.stop_clips();
                                            cx.notify();
                                        })),
                                )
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
                Tab::Board => c.child(fade("board", grid)),
                Tab::Voice => c.child(fade("voice", self.voice(cx))),
                Tab::Market => c.child(fade("market", self.market_view(cx))),
            })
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
                std::iter::once((
                    t("Wie Mikrofon", "Same as mic").to_string(),
                    t("Clips direkt im gewählten Mikrofon", "Clips right in the chosen microphone").to_string(),
                    self.settings.direct,
                ))
                .chain(self.devices.routes.iter().map(|r| {
                    (
                        r.capture.name.clone(),
                        String::new(),
                        !self.settings.direct && self.settings.route.as_ref() == Some(&r.pair()),
                    )
                }))
                .collect(),
            ),
        };
        let limit = window.viewport_size().height
            - px(HEADER
                + 84.
                + if which == Choice::Cable && !self.settings.direct {
                    44.
                } else {
                    0.
                });
        let mut list = col()
            .id("options")
            .max_h(limit)
            .overflow_y_scroll()
            .gap(px(SMALL));
        if options.is_empty() {
            list=list.child(label(if which==Choice::Cable {
                t("VB-CABLE oder Virtual Audio Cable benötigt ein aktives Wiedergabe- und Aufnahmegerät.", "VB-CABLE or Virtual Audio Cable needs an active playback and recording device.")
            } else {t("Kein aktives Gerät gefunden.", "No active device found.")}).p(px(XS)));
        }
        for (i, (name, subtitle, selected)) in options.into_iter().enumerate() {
            list = list.child(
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
                    .on_click(cx.listener(move |s, _, _, cx| s.choose(which, i, cx))),
            );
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
            .when_some(self.menu, |v, which| {
                v.child(fade("dialog", self.dialog(which, window, cx)))
            })
            .when_some(self.editor, |v, (id, action)| {
                v.when_some(self.pads.iter().find(|p| p.id == id), |v, pad| {
                    v.child(fade("clip-options", self.clip_options(pad, action, cx)))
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
