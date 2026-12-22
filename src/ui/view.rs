use super::*;
use gpui::WindowControlArea as Area;

mod guide;
mod settings;
mod voice;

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
/// Follows a dragged level through the whole window. Listeners of an element
/// miss the pointer as soon as a page or dialog lies above it.
fn drag_events(studio: Entity<Studio>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let moved = studio.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && moved.read(cx).drag.is_some() {
                    moved.update(cx, |s, cx| if e.pressed_button == Some(MouseButton::Left) {
                        s.adjust(e.position, cx);
                    } else {
                        s.end_drag();
                    });
                }
            });
            window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && e.button == MouseButton::Left && studio.read(cx).drag.is_some() {
                    studio.update(cx, |s, _| s.end_drag());
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// What a control does, shown after a moment under the pointer.
struct Tip {
    text: SharedString,
    keys: &'static str,
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // Tooltips are drawn apart from the window and inherit nothing.
        fade("tip", div().pl(px(XXS)).pt(px(SMALL)).child(
            row()
                .max_w(px(TIP_WIDTH))
                .gap(px(XS))
                .px(px(XS))
                .py(px(SMALL))
                .rounded(px(RAD_SM))
                .bg(rgb(pal().active))
                .font_family(FONT)
                .text_size(px(LABEL))
                .line_height(relative(1.25))
                .text_color(rgb(pal().text))
                .child(div().min_w_0().child(self.text.clone()))
                .when(!self.keys.is_empty(), |r| r.child(
                    div().flex_none().font_family(MONO).text_size(px(TINY))
                        .text_color(rgb(pal().soft)).child(self.keys))),
        ))
    }
}

fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    tip_with(text, "")
}

fn tip_with(text: impl Into<SharedString>, keys: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| cx.new(|_| Tip { text: text.clone(), keys }).into()
}

/// The symbol or picture of a profile.
fn profile_icon(mark: &Icon, side: f32, color: u32) -> AnyElement {
    let symbol = |name: &str| SYMBOLS.iter().find(|(n, _)| *n == name).map_or(Glyph::Profile, |(_, glyph)| *glyph);
    match mark {
        Icon::Person => icon(Glyph::Profile, side, color).into_any_element(),
        Icon::Symbol(name) => icon(symbol(name), side, color).into_any_element(),
        Icon::Image(path) => img(path.clone())
            .size(px(side))
            .flex_none()
            .rounded(px(SMALL))
            .with_fallback(move || icon(Glyph::Profile, side, color).into_any_element())
            .into_any_element(),
    }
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
            .h_full()
            .child(self.tab(Tab::Board, Glyph::Board, "Soundboard", cx))
            .child(self.tab(Tab::Voice, Glyph::Voice, t("Stimme", "Voice"), cx))
            .child(self.tab(Tab::Market, Glyph::Market, t("Marktplatz", "Market"), cx));
        let profiles = self.profile_switch(window, cx);
        // Help has its own button.
        let settings = self.menu.is_some_and(|page| page != Page::Help);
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
            // One surface with the settings navigation.
            .when(self.menu.is_some() || self.guiding(), |v| v.bg(rgb(pal().field)))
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
            .child(profiles)
            .child(
                center()
                    .id("help")
                    .tooltip(tip(t("Hilfe", "Help")))
                    .w(px(CAPTION_BUTTON))
                    .h_full()
                    .cursor_pointer()
                    .when(self.menu == Some(Page::Help), |v| v.bg(rgb(pal().tile)))
                    .hover(|v| v.bg(rgb(pal().hover)))
                    .child(icon(Glyph::Help, MD, if self.menu == Some(Page::Help) { pal().text } else { pal().light }))
                    .on_click(cx.listener(|s, _, _, cx| {
                        if s.menu == Some(Page::Help) {
                            s.close_settings(cx);
                        } else {
                            s.editor = None;
                            s.open_settings(Page::Help, cx);
                        }
                    })),
            )
            .child(
                center()
                    .id("settings")
                    .tooltip(tip(t("Einstellungen", "Settings")))
                    .w(px(CAPTION_BUTTON))
                    .h_full()
                    .cursor_pointer()
                    .when(settings, |v| v.bg(rgb(pal().tile)))
                    .hover(|v| v.bg(rgb(pal().hover)))
                    .child(icon(Glyph::Gear, MD, if settings { pal().text } else { pal().light }))
                    .on_click(cx.listener(|s, _, _, cx| {
                        if s.menu.is_some() {
                            s.close_settings(cx);
                        } else {
                            s.editor = None;
                            s.open_settings(Page::Mic, cx);
                        }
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

    /// The profile in use. Arrows step through, the name opens the list.
    fn profile_switch(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let open = self.popup.as_ref().is_some_and(|p| matches!(p.target, Target::Profiles));
        // In a small window the bar needs its room to be dragged.
        let arrows = self.settings.profiles.len() > 1 && window.viewport_size().width >= px(960.);
        let arrow = |id: &'static str, glyph, back: bool| {
            center()
                .id(id)
                .w(px(LG))
                .h_full()
                .cursor_pointer()
                .hover(|v| v.bg(rgb(pal().hover)))
                .child(icon(glyph, TITLE, pal().soft))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.finish_naming(true);
                    s.cycle_profile(back, cx);
                }))
        };
        let profile = &self.settings.profiles[self.settings.profile];
        let name = profile.title().to_owned();
        let mark = profile_icon(&profile.icon, MD, pal().light);
        row()
            .h_full()
            .flex_none()
            .when(arrows, |r| r.child(arrow("profile-back", Glyph::Back, true)
                .tooltip(tip_with(t("Vorheriges Profil", "Previous profile"), t("Strg+Umschalt+Tab", "Ctrl+Shift+Tab")))))
            .child(
                button("profile-menu")
                    .tooltip(tip(t("Profil wechseln", "Switch profile")))
                    .h_full()
                    .rounded_none()
                    .text_size(px(BODY))
                    .text_color(rgb(pal().text))
                    .when(open, |b| b.bg(rgb(pal().tile)))
                    .child(mark)
                    .child(div().max_w(px(PROFILE_WIDTH)).truncate().child(name))
                    .child(icon(Glyph::Down, SM, pal().soft))
                    .on_click(cx.listener(|s, e: &ClickEvent, _, cx| {
                        s.finish_naming(true);
                        s.message = None;
                        // Unlike the other menus it leaves an open settings page alone.
                        s.popup = Some(Popup {
                            at: point(e.position().x - px(MASTER), px(HEADER)),
                            target: Target::Profiles,
                        });
                        cx.notify();
                    })),
            )
            .when(arrows, |r| r.child(arrow("profile-next", Glyph::Next, false)
                .tooltip(tip_with(t("Nächstes Profil", "Next profile"), t("Strg+Tab", "Ctrl+Tab")))))
    }

    /// The text of the field in use, with caret and selection.
    fn text_area(&self, hint: impl Into<SharedString>, cx: &mut Context<Self>) -> Div {
        let (entity, focus) = (cx.entity(), self.focus.clone());
        let (caret, shift) = (self.caret(), self.text_shift.clone());
        let empty = self.typing().is_empty();
        let text: SharedString = if empty { hint.into() } else { self.typing().to_owned().into() };
        let area = canvas(
            move |bounds, window, _| {
                let style = window.text_style();
                let run = TextRun {
                    len: text.len(),
                    font: style.font(),
                    color: if empty { rgb(pal().soft).into() } else { style.color },
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let size = style.font_size.to_pixels(window.rem_size());
                let line = window.text_system().shape_line(text, size, &[run], None);
                let x = |at: usize| if empty { 0. } else { f32::from(line.x_for_index(at)) };
                // Scroll just as far as the caret needs.
                let room = (f32::from(bounds.size.width) - 2.).max(0.);
                let most = if empty { 0. } else { (f32::from(line.width) - room).max(0.) };
                let at = x(caret.at);
                let offset = shift.get().min(at).max(at - room).clamp(0., most);
                shift.set(offset);
                let marks = (x(caret.range().start) - offset, x(caret.range().end) - offset, at - offset);
                let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                (line, offset, marks, hitbox)
            },
            move |bounds, (line, offset, (start, end, at), hitbox), window, cx| {
                window.handle_input(&focus, ElementInputHandler::new(bounds, entity.clone()), cx);
                let (left, top) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                let height = f32::from(bounds.size.height);
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    if end > start {
                        window.paint_quad(fill(
                            Bounds::new(point(px(left + start), px(top)), size(px(end - start), px(height))),
                            rgba(pal().accent << 8 | 0x50),
                        ));
                    }
                    line.paint(point(px(left - offset), bounds.origin.y), bounds.size.height, TextAlign::Left, None, window, cx).ok();
                    strip(window, left + at, top + 1., 1.5, height - 2., 0., pal().accent);
                });
                let index = move |x: Pixels| line.closest_index_for_x(x - px(left - offset));
                let (down, moved) = (entity.clone(), entity.clone());
                let find = index.clone();
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && hitbox.is_hovered(window) {
                        down.update(cx, |s, cx| {
                            s.selecting = e.click_count == 1;
                            s.point_at(find(e.position.x), e.click_count, e.modifiers.shift, cx);
                        });
                    }
                });
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && moved.read(cx).selecting {
                        moved.update(cx, |s, cx| if e.pressed_button == Some(MouseButton::Left) {
                            s.point_at(index(e.position.x), 1, true, cx);
                        } else {
                            s.selecting = false;
                        });
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && entity.read(cx).selecting {
                        entity.update(cx, |s, _| s.selecting = false);
                    }
                });
            },
        );
        div().relative().flex_1().min_w_0().h(px(MD + 2.)).cursor_text()
            .child(area.absolute().size_full())
    }

    /// The number of a level. A click lets the user type another one.
    fn value(&self, gain: Gain, desk: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let what = Named::Level(gain, desk);
        let (_, now) = self.level(gain);
        let field = row()
            .id(SharedString::from(format!("value-{gain:?}-{desk}")))
            .relative()
            .h(px(MD + 2.))
            .px(px(SMALL))
            .rounded(px(SMALL))
            .whitespace_nowrap()
            .cursor_text();
        if self.field() == Some(Field::Name(what)) {
            field
                .w(px(PERCENT))
                .bg(rgb(pal().base))
                .text_color(rgb(pal().text))
                .child(self.text_area(now, cx))
                .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                    s.finish_naming(true);
                    cx.notify();
                }))
        } else {
            field
                .tooltip(tip(t("Klicken und Wert eintippen", "Click to type a value")))
                .hover(|v| v.bg(rgb(pal().hover)).text_color(rgb(pal().text)))
                .child(now)
                .on_click(cx.listener(move |s, _, window, cx| {
                    cx.stop_propagation();
                    s.finish_naming(true);
                    window.focus(&s.focus, cx);
                    let text = s.typed_level(gain);
                    s.start_typing(what, text);
                    cx.notify();
                }))
        }
    }

    fn slider(&self, gain: Gain, cx: &mut Context<Self>) -> Div {
        let (fraction, _) = self.level(gain);
        // Levels with a neutral middle fill from there.
        let from = if gain.signed(&mut self.settings.voice.clone()).is_some() { 0.5 } else { 0. };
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
                if fraction != from {
                    strip(w, x + from.min(fraction) * width, y - TRACK_HEIGHT / 2., (fraction - from).abs() * width, TRACK_HEIGHT, TRACK_HEIGHT / 2., pal().fill);
                }
                if matches!(gain, Gain::Hue) {
                    // The track itself shows what there is to choose.
                    let steps = 48;
                    let part = width / steps as f32;
                    for i in 0..steps {
                        let hue = 360. * i as f32 / steps as f32;
                        strip(w, x + i as f32 * part, y - TRACK_HEIGHT, part + 0.5, 2. * TRACK_HEIGHT, 0., oklch(0.72, 0.14, hue));
                    }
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
                row()
                    .w(px(PERCENT))
                    .flex_none()
                    .justify_end()
                    .text_size(px(LABEL))
                    .text_color(rgb(pal().light))
                    // The number itself ends where it always did.
                    .child(self.value(gain, false, cx).mr(px(-SMALL))),
            )
    }

    /// The full name, which rarely fits on the desk, and what a click does.
    fn device_tip(which: Page, text: &str) -> String {
        format!("{text} · {}", match which {
            Page::Mic => t("Mikrofon wählen", "Choose microphone"),
            Page::Phones => t("Kopfhörer wählen", "Choose headphones"),
            _ => t("Mix-Ausgang wählen", "Choose mix output"),
        })
    }

    fn select(&self, which: Page, text: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let id = match which {
            Page::Mic => "mic",
            Page::Phones => "phones",
            _ => "cable",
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
            .tooltip(tip(Self::device_tip(which, text)))
            .child(div().truncate().child(text.to_owned()))
            .child(icon(Glyph::Down, TITLE, pal().soft))
            .on_click(cx.listener(move |s, _, _, cx| s.open_settings(which, cx)))
    }

    /// Level of a control as a fraction of its range, and the text shown next to it.
    pub(super) fn level(&self, gain: Gain) -> (f32, String) {
        let voice = &self.settings.voice;
        if let Some((value, range)) = gain.signed(&mut voice.clone()) {
            let unit = if matches!(gain, Gain::Pitch) { "st" } else { "dB" };
            return ((*value + range) as f32 / (2 * range) as f32,
                if *value == 0 { format!("0 {unit}") } else { format!("{value:+} {unit}") });
        }
        let (level, max) = match gain {
            Gain::Pitch | Gain::Bass | Gain::Mid | Gain::Treble => unreachable!(),
            Gain::Hue => {
                let hue = match self.settings.look.accent {
                    Accent::Hue(hue) => hue,
                    Accent::Hex(color) => hue_of(color) as u16,
                    Accent::Neutral => return (0., "–".into()),
                };
                return (hue as f32 / 359., format!("{hue}°"));
            }
            Gain::Distortion => (voice.distortion_level, 100),
            Gain::Radio => (voice.radio_level, 100),
            Gain::Metal => (voice.metal_level, 100),
            Gain::Mic => (self.settings.mic_gain, crate::bus::MAX_GAIN),
            Gain::Monitor => (self.settings.monitor_gain, 100),
            Gain::Board => (self.settings.clip_gain, 100),
            Gain::Denoise => (voice.denoise_level, 100),
            Gain::Gate => (voice.gate_level, crate::voice::GATE_RANGE),
            Gain::Compress => (voice.compress_level, 100),
            Gain::Echo => (voice.echo_level, 100),
            Gain::Clip(id) => (self.pads.iter().find(|pad| pad.id == id)
                .and_then(|pad| self.settings.clip_volumes.get(&pad.identity()).copied())
                .unwrap_or(100), 100),
            Gain::EchoDuration => (voice.echo_duration, 100),
        };
        let text = match gain {
            Gain::Gate => format!("{} dB", crate::voice::gate_db(level)),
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
                    strip(w, x - half, y, FADER_WIDTH, top + height - y, half, p.fill);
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
    fn device(&self, which: Page, text: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let id = match which {
            Page::Mic => "strip-mic",
            Page::Phones => "strip-phones",
            _ => "strip-cable",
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
            .tooltip(tip(Self::device_tip(which, text)))
            .child(div().min_w_0().truncate().child(text.to_owned()))
            .on_click(cx.listener(move |s, _, _, cx| s.open_settings(which, cx)))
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
                    .child(self.value(gain, true, cx)),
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
                self.device(Page::Mic, mic.map(|d| d.short()).unwrap_or(t("Auswählen", "Choose")), cx),
                Gain::Mic,
                foot("mute", if self.muted { Glyph::Mute } else { Glyph::Mic }, !self.muted)
                    .tooltip(tip(if self.muted { t("Stumm aus", "Unmute") } else { t("Mikrofon stummschalten", "Mute microphone") }))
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
                    .tooltip(tip(t("Abspielverhalten", "Playback behavior")))
                    .w_full()
                    .h(px(BUTTON))
                    .rounded(px(RAD_SM))
                    .bg(rgb(pal().tile))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(pal().hover)))
                    .text_size(px(TINY))
                    .text_color(rgb(pal().soft))
                    .child(t("Abspielen", "Playback"))
                    .on_click(cx.listener(|s, _, _, cx| s.open_settings(Page::Sounds, cx))),
                Gain::Board,
                foot("stop", Glyph::Stop, false).tooltip(tip_with(t("Alle Clips stoppen", "Stop all clips"), "Esc")).on_click(cx.listener(|s, _, _, cx| {
                    s.stop_clips();
                    cx.notify();
                })),
                cx,
            ))
            .child(self.channel(
                Strip::Monitor,
                Glyph::Headphones,
                t("Mithören", "Monitor"),
                self.device(Page::Phones, phones.map(|d| d.short()).unwrap_or(t("Auswählen", "Choose")), cx),
                Gain::Monitor,
                foot("monitor", Glyph::Headphones, self.monitor || self.waiting.monitor)
                    .tooltip(tip(if self.monitor || self.waiting.monitor {
                        t("Mithören aus", "Turn off monitor")
                    } else {
                        t("Mithören an: Du hörst dich selbst", "Turn on monitor: hear yourself")
                    })).on_click(cx.listener(|s, _, _, cx| {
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
        let waiting = self.follows_discord() && self.engine.is_none();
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
                Page::Mix,
                if self.settings.direct {
                    mic.map(|d| d.short()).unwrap_or(t("Wie Mikrofon", "Same as mic"))
                } else {
                    route.map(|r| r.name()).unwrap_or(if self.cable_chosen() {
                        t("Kabel fehlt", "Cable missing")
                    } else {
                        t("Ausgang fehlt", "Output missing")
                    })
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
                    .tooltip(tip(match id {
                        "fx-denoise" => t("Dämpft Lüfter und Tippen", "Dampens fans and typing"),
                        "fx-pitch" => t("Stimme tiefer oder höher", "Deeper or higher voice"),
                        "fx-gate" => t("Schließt, wenn du nicht sprichst", "Closes while you are not talking"),
                        "fx-echo" => t("Wie in einem großen Raum", "Like in a large room"),
                        "fx-echo-duration" => t("Abstand der Wiederholungen", "Time between repeats"),
                        "fx-comp" => t("Gleicht Leises und Lautes an", "Evens out quiet and loud parts"),
                        _ => t("Senkt tiefes Brummen", "Reduces low hum"),
                    }))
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
                    .tooltip(tip(if on { t("Ausschalten", "Turn off") } else { t("Einschalten", "Turn on") }))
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
                    .child(div().whitespace_nowrap().font_family(MONO).text_size(px(TINY)).text_color(rgb(pal().soft))
                        .map(|v| match gain {
                            Some(gain) => v.child(self.value(gain, true, cx)),
                            None => v.child(row().h(px(MD + 2.)).child(text)),
                        }))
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
                            .child(preset("voice-natural", Glyph::Natural).tooltip(tip(t("Natürlich", "Natural")))
                                .on_click(cx.listener(|s, _, _, cx| s.voice_preset(Preset::Natural, cx))))
                            .child(preset("voice-deep", Glyph::Deep).tooltip(tip(t("Tief", "Deep")))
                                .on_click(cx.listener(|s, _, _, cx| s.voice_preset(Preset::Deep, cx))))
                            .child(preset("voice-high", Glyph::High).tooltip(tip(t("Hoch", "High")))
                                .on_click(cx.listener(|s, _, _, cx| s.voice_preset(Preset::High, cx)))),
                    )
                    .child(
                        row()
                            .gap(px(SMALL))
                            .child(preset("voice-robot", Glyph::Robot).tooltip(tip(t("Roboter", "Robot")))
                                .on_click(cx.listener(|s, _, _, cx| s.voice_preset(Preset::Robot, cx))))
                            .child(preset("voice-reset", Glyph::Reload).tooltip(tip(t("Zurück zur Stimme davor", "Back to the voice before")))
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
        id: impl Into<ElementId>,
        glyph: Glyph,
        text: impl Into<SharedString>,
        danger: bool,
        action: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let color = if danger { pal().danger } else { pal().light };
        self.entry_with(id, icon(glyph, MD, color).into_any_element(), text, danger, action, cx)
    }

    fn entry_with(
        &self,
        id: impl Into<ElementId>,
        mark: AnyElement,
        text: impl Into<SharedString>,
        danger: bool,
        action: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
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
            .child(mark)
            .child(div().flex_1().min_w_0().truncate().child(text.into()))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.popup = None;
                action(s, cx);
                cx.notify();
            }))
    }

    fn popup_entries(&self, target: &Target, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let line = || div().h(px(1.)).flex_none().mx(px(XS)).my(px(2.)).bg(rgb(pal().track)).into_any_element();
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
                items.push(row().h(px(ROW + SMALL)).px(px(XS)).gap(px(XS))
                    .child(icon(Glyph::Speaker, MD, pal().light))
                    .child(self.slider(Gain::Clip(id), cx).flex_1().min_w_0())
                    .into_any_element());
                items.push(line());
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
                let choose = |which: Page| move |s: &mut Self, cx: &mut Context<Self>| s.open_settings(which, cx);
                match strip {
                    Strip::Mic => {
                        items.push(self.entry("pop-device", Glyph::Mic, t("Mikrofon wählen", "Choose microphone"), false,
                            choose(Page::Mic), cx).into_any_element());
                        items.push(line());
                        items.push(self.entry("pop-mute", if self.muted { Glyph::Mic } else { Glyph::Mute },
                            if self.muted { t("Stumm aus", "Unmute") } else { t("Stummschalten", "Mute") }, false,
                            |s, _| s.set_mute(!s.muted), cx).into_any_element());
                        items.push(self.entry("pop-reset", Glyph::Reload, t("Pegel zurücksetzen", "Reset level"), false,
                            |s, cx| s.reset_level(Gain::Mic, cx), cx).into_any_element());
                    }
                    Strip::Clips => {
                        items.push(self.entry("pop-playback", Glyph::Sliders, t("Abspielverhalten", "Playback behavior"), false,
                            |s, cx| s.open_settings(Page::Sounds, cx), cx).into_any_element());
                        items.push(line());
                        items.push(self.entry("pop-stop", Glyph::Stop, t("Alle stoppen", "Stop all"), false,
                            |s, _| s.stop_clips(), cx).into_any_element());
                        items.push(self.entry("pop-reset", Glyph::Reload, t("Pegel zurücksetzen", "Reset level"), false,
                            |s, cx| s.reset_level(Gain::Board, cx), cx).into_any_element());
                    }
                    Strip::Monitor => {
                        items.push(self.entry("pop-device", Glyph::Headphones, t("Kopfhörer wählen", "Choose headphones"), false,
                            choose(Page::Phones), cx).into_any_element());
                        items.push(line());
                        items.push(self.entry("pop-monitor", Glyph::Headphones,
                            if self.monitor || self.waiting.monitor { t("Mithören aus", "Turn off monitor") } else { t("Mithören an", "Turn on monitor") }, false,
                            |s, cx| s.set_monitor(!s.monitor && !s.waiting.monitor, cx), cx).into_any_element());
                        items.push(self.entry("pop-reset", Glyph::Reload, t("Pegel zurücksetzen", "Reset level"), false,
                            |s, cx| s.reset_level(Gain::Monitor, cx), cx).into_any_element());
                    }
                    Strip::Output => {
                        let live = self.live() || self.waiting.mix;
                        items.push(self.entry("pop-route", Glyph::Cable, t("Weg zu Discord wählen", "Choose route to Discord"), false,
                            choose(Page::Mix), cx).into_any_element());
                        items.push(line());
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
            Target::Profiles => {
                for (i, profile) in self.settings.profiles.iter().enumerate() {
                    let on = i == self.settings.profile;
                    items.push(self.entry_with(("pop-profile", i),
                        profile_icon(&profile.icon, MD, if on { pal().accent } else { pal().light }),
                        profile.title().to_owned(), false, move |s, cx| s.switch_profile(i, cx), cx)
                        .when(on, |v| v.font_weight(FontWeight::SEMIBOLD)
                            .child(icon(Glyph::Check, TITLE, pal().accent))).into_any_element());
                }
                items.push(line());
                if self.settings.profiles.len() < MAX_PROFILES {
                    items.push(self.entry("pop-new", Glyph::Plus, t("Neues Profil", "New profile"), false,
                        |s, cx| s.add_profile(None, cx), cx).into_any_element());
                }
                items.push(self.entry("pop-manage", Glyph::Gear, t("Profile verwalten", "Manage profiles"), false,
                    |s, cx| s.open_settings(Page::Profiles, cx), cx).into_any_element());
            }
            Target::Voice(i) => {
                items.push(self.entry("pop-voice-name", Glyph::Edit, t("Name und Icon ändern", "Change name and icon"), false,
                    move |s, _| if let Some(saved) = s.settings.voices.get(i) {
                        let name = saved.name.clone();
                        s.start_typing(Named::Voice(i), name);
                    }, cx).into_any_element());
                items.push(self.entry("pop-voice-update", Glyph::Download, t("Mit jetzigem Klang ersetzen", "Replace with current sound"), false,
                    move |s, _| {
                        let voice = s.settings.voice;
                        if let Some(saved) = s.settings.voices.get_mut(i) {
                            saved.voice = voice;
                            s.save();
                        }
                    }, cx).into_any_element());
                items.push(line());
                items.push(self.entry("pop-voice-delete", Glyph::Trash, t("Stimme löschen", "Delete voice"), true,
                    move |s, _| s.dropping = Some(Named::Voice(i)), cx).into_any_element());
            }
            Target::Level(gain) => {
                items.push(self.entry("pop-reset", Glyph::Reload, t("Standardwert", "Default value"), false,
                    move |s, cx| s.reset_level(gain, cx), cx).into_any_element());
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
            .tooltip(tip(if tiles { t("Als Liste zeigen", "Show as list") } else { t("Als Kacheln zeigen", "Show as tiles") }))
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
            .tooltip(tip(t("Mehr", "More")))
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
        // Only the name itself, so the tip does not get in the way of playing.
        let name = |limit: usize| {
            let title = pad.title().to_string();
            div().id(("pad-name", id)).truncate()
                .when(title.chars().count() > limit, |v| v.tooltip(tip(title.clone())))
                .child(title)
        };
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
                            name(12)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(TITLE)),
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
                        .child(name(40))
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
        let on = self.tab == which && self.menu.is_none() && !self.guiding();
        button(match which {
            Tab::Board => "tab-board",
            Tab::Voice => "tab-voice",
            Tab::Market => "tab-market",
        })
        // Same shape as the other title bar buttons.
        .h_full()
        .px(px(SM))
        .rounded_none()
        .text_size(px(BODY))
        .when(on, |b| {
            b.bg(rgb(pal().tile))
                .text_color(rgb(pal().text))
        })
        .when(!on, |b| b.text_color(rgb(pal().soft)))
        .child(icon(glyph, MD, if on { pal().text } else { pal().soft }))
        .child(text)
        .on_click(cx.listener(move |s, _, _, cx| {
            s.finish_naming(true);
            s.dropping = None;
            s.menu = None;
            s.close_panel();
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

    fn search_field(&self, id: &'static str, field: Field, hint: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        let query = self.text(field);
        row()
            .id(id)
            .relative()
            .flex_1()
            .min_w_0()
            .gap(px(XS))
            .h(px(ROW))
            .pl(px(XS))
            .pr(px(SMALL))
            .rounded(px(RAD))
            .cursor_text()
            .child(icon(Glyph::Search, MD, pal().soft))
            .child(if self.field() == Some(field) {
                self.text_area(hint, cx)
            } else {
                div().flex_1().min_w_0().truncate()
                    .when(query.is_empty(), |v| v.text_color(rgb(pal().soft)))
                    .child(if query.is_empty() { hint.to_owned() } else { query.to_owned() })
            })
            .on_click(cx.listener(|s, _, window, cx| {
                window.focus(&s.focus, cx);
                if s.menu.is_some() {
                    s.settings_searching = true;
                } else {
                    s.searching = s.tab == Tab::Board;
                }
                cx.notify();
            }))
    }

    fn market_view(&self, cx: &mut Context<Self>) -> Div {
        let m = &self.market;
        let field = self.search_field("search", Field::Market, t("Suchen …", "Search …"), cx)
            .bg(rgb(pal().tile))
            .when(!m.query.is_empty(), |r| {
                r.child(
                    square("clear")
                        .tooltip(tip_with(t("Suche leeren", "Clear search"), "Esc"))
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
                        .tooltip(tip(if added {
                            t("Im Soundboard zeigen", "Show on soundboard")
                        } else {
                            t("Zum Soundboard hinzufügen", "Add to soundboard")
                        }))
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
                            s.market.show_filters = !s.market.show_filters;
                            cx.notify();
                        })))
                    .child(self.layout_button(cx).bg(rgb(pal().tile)).size(px(ROW)))
                    .child(button("paste-link").tooltip(tip(t("Link von uwupad.me oder Myinstants", "Link from uwupad.me or Myinstants"))).h(px(ROW)).bg(rgb(pal().tile))
                        .child(icon(Glyph::Link, TITLE, pal().light))
                        .child(t("Link einfügen", "Paste link"))
                        .on_click(cx.listener(|s, _, _, cx| s.paste_link(cx)))),
            )
            .when(m.show_filters, |c| c.child(self.filter_bar(cx)))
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
        let (glyph, color) = match action {
            ClipAction::Record(_) => (Glyph::Keyboard, pal().light),
            ClipAction::Remove => (Glyph::Remove, pal().light),
            ClipAction::Delete => (Glyph::Trash, pal().danger),
        };
        let mut panel = col()
            .occlude()
            .bg(rgb(pal().field))
            .rounded(px(MD))
            .w(px(DIALOG_WIDTH))
            .p(px(MD))
            .gap(px(SM))
            .child(row().gap(px(XS))
                .child(icon(glyph, MD, color))
                .child(title(heading.to_string()).flex_1().min_w_0().truncate())
                .child(square("close-clip").mr(px(-XXS)).rounded(px(RAD_SM))
                    .tooltip(tip_with(t("Schließen", "Close"), "Esc"))
                    .child(icon(Glyph::Close, MD, pal().text))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.editor = None;
                        s.message = None;
                        cx.notify();
                    }))));
        let back = button("back")
            .h(px(ROW + SMALL))
            .px(px(SM))
            .child(t("Abbrechen", "Cancel"))
            .tooltip(tip_with(t("Nichts ändern", "Change nothing"), "Esc"))
            .on_click(cx.listener(|s, _, _, cx| {
                s.editor = None;
                s.message = None;
                cx.notify();
            }));
        match action {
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
                        .when(shortcut.is_some(), |v| v.child(button("unbind").h(px(ROW + SMALL))
                            .child(t("Kürzel entfernen", "Remove shortcut"))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.bind(id, None);
                                cx.notify();
                            }))))
                        .child(back)
                        .when_some(pending, |r, key| r.child(guide::primary("save-shortcut")
                            .tooltip(tip_with(t("Speichern", "Save"), t("Eingabe", "Enter")))
                            .child(t("Speichern", "Save"))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.bind(id, Some(key));
                                cx.notify();
                            })))));

            }
            ClipAction::Remove | ClipAction::Delete => {
                let delete = action == ClipAction::Delete;
                let text = if !delete && pad.file.is_some() {
                    t("Die Datei bleibt auf deinem PC.", "The file stays on your PC.")
                } else if !delete {
                    t("Du kannst Standardsounds unten im Board wiederherstellen.", "You can restore default sounds at the end of the board.")
                } else if self.settings.profiles.len() > 1 {
                    t("Der Sound verschwindet aus allen Profilen. Das geht nicht zurück.", "The sound disappears from every profile. This cannot be undone.")
                } else {
                    t("Das geht nicht zurück.", "This cannot be undone.")
                };
                let confirm = t("Bestätigen", "Confirm");
                let keys = t("Eingabe", "Enter");
                panel = panel
                    .child(row().h(px(ROW + SMALL)).px(px(SM)).rounded(px(RAD_SM)).bg(rgb(pal().tile))
                        .child(div().truncate().child(pad.title().to_string())))
                    .child(label(text))
                    .child(row().justify_end().gap(px(XS))
                        .child(back)
                        .child(if delete {
                            button("confirm-action").h(px(ROW + SMALL)).px(px(MD))
                                .bg(rgb(pal().active)).text_color(rgb(pal().danger))
                        } else {
                            guide::primary("confirm-action")
                        }
                            .tooltip(tip_with(confirm, keys))
                            .child(if delete { t("Endgültig löschen", "Delete permanently") } else { t("Entfernen", "Remove") })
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
        let shown = self.shown_pads();
        let grid = col()
            .id("clips")
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .gap(px(XXS))
            .flex_1()
            .min_h_0()
            .children(sound_rows(&shown, columns, |i, pad| self.pad(pad, i, cx)))
            .when(shown.is_empty() && !self.board_query.is_empty(), |c| c.child(
                center().flex_none().h(px(PAD_TILE)).child(label(t("Kein Sound gefunden.", "No sound found.")))))
            .when(!self.settings.hidden_cues.is_empty() && self.board_query.is_empty(), |c| {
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
            .gap(px(XS))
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
                        .tooltip(tip(t("Später", "Later")))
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
                            .gap(px(SMALL))
                            .child(self.search_field("board-search", Field::Board,
                                t("Sounds suchen …", "Search sounds …"), cx)
                                .bg(rgb(pal().field))
                                .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                                    if std::mem::take(&mut s.searching) {
                                        cx.notify();
                                    }
                                }))
                                .when(!self.board_query.is_empty(), |r| r.child(
                                    square("board-clear")
                                        .tooltip(tip_with(t("Suche leeren", "Clear search"), "Esc"))
                                        .size(px(LG - SMALL))
                                        .child(icon(Glyph::Close, BODY, pal().soft))
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            cx.stop_propagation();
                                            s.clear_search();
                                            cx.notify();
                                        })))))
                            .child(self.layout_button(cx).bg(rgb(pal().field)).size(px(ROW)))
                            .child(
                                button("add")
                                    .tooltip(tip(t("Audiodateien wählen oder ins Fenster ziehen", "Choose audio files or drag them into the window")))
                                    .h(px(ROW))
                                    .bg(rgb(pal().field))
                                    .child(icon(Glyph::Plus, TITLE, pal().light))
                                    .child(if self.importing { t("Lädt …", "Loading …") } else { t("Hinzufügen", "Add") })
                                    .on_click(cx.listener(|s, _, _, cx| s.import(cx))),
                            )
                            .child(
                                button("stop-all")
                                    .tooltip(tip_with(t("Alle Sounds stoppen", "Stop all sounds"), "Esc"))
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
                Tab::Voice => c.child(fade("voice-tab", self.voice_view(cx))),
                Tab::Market => c.child(fade("market", self.market_view(cx))),
            })
            // The Voice tab shows the same effects in full.
            .when(!self.rack_below && self.tab != Tab::Voice, |c| c.child(self.rack(cx)))
    }

    /// Filters of the Market. Every click applies at once.
    fn filter_bar(&self, cx: &mut Context<Self>) -> Div {
        let now = self.market.filters;
        let source = |id: &'static str, text: &'static str, source: Option<Source>, cx: &mut Context<Self>| {
            settings::segment(id, text, now.source == source)
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.apply_filters(Filters { source, ..s.market.filters }, cx);
                }))
        };
        let option = |id: &'static str, text: &'static str, on: bool, next: Filters, cx: &mut Context<Self>| {
            button(id)
                .h(px(ROW))
                .bg(rgb(if on { pal().active } else { pal().field }))
                .when(on, |b| b.text_color(rgb(pal().text)))
                .when(on, |b| b.child(icon(Glyph::Check, SM, pal().accent)))
                .child(text)
                .on_click(cx.listener(move |s, _, _, cx| s.apply_filters(next, cx)))
        };
        row()
            .flex_none()
            .flex_wrap()
            .gap(px(SMALL))
            .child(settings::segments([
                source("filter-all-sources", t("Alle Quellen", "All sources"), None, cx),
                source("filter-uwupad", "uwupad", Some(Source::Uwupad), cx),
                source("filter-myinstants", "Myinstants", Some(Source::Myinstants), cx),
            ]).bg(rgb(pal().field)))
            .child(option("title-only", t("Alle Wörter im Titel", "All words in title"), now.title,
                Filters { title: !now.title, ..now }, cx))
            .child(option("hide-added", t("Ohne Sounds im Board", "Hide sounds on board"), now.hide_added,
                Filters { hide_added: !now.hide_added, ..now }, cx))
            .child(option("alphabetical", t("A–Z sortieren", "Sort A–Z"), now.alphabetical,
                Filters { alphabetical: !now.alphabetical, ..now }, cx))
            .when(now != Filters::default(), |r| r.child(
                button("reset-filters").h(px(ROW)).child(t("Zurücksetzen", "Reset"))
                    .on_click(cx.listener(|s, _, _, cx| s.apply_filters(Filters::default(), cx)))))
    }

    fn cable_download(&self, cx: &mut Context<Self>) -> impl IntoElement {
        button("get-cable").bg(rgb(pal().tile))
            .child(t("VB-CABLE herunterladen ↗", "Download VB-CABLE ↗"))
            .on_click(cx.listener(|_, _, _, cx| cx.open_url("https://vb-audio.com/Cable/")))
    }
}

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Room left of the desk decides how many soundboard tiles fit in a row.
        let desk = 3. * STRIP + MASTER + 2. * XS + 4. * XS + 1.;
        let room = f32::from(window.viewport_size().width) - desk - 3. * XS;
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
            .child(drag_events(cx.entity()))
            .child(self.bar(window, cx))
            .child(
                col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(XS))
                    .p(px(XS))
                    .child(
                        row()
                            .flex_1()
                            .min_h_0()
                            .items_start()
                            .gap(px(XS))
                            .child(self.desk(cx))
                            .child(self.board(cx).h_full()),
                    )
                    .when(self.rack_below && self.tab != Tab::Voice, |c| c.child(self.rack(cx))),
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
                v.child(fade("guide", self.guide_page(panel, cx)))
            })
            .when_some(self.menu, |v, which| {
                v.child(fade("settings-page", self.settings_page(which, cx)))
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
                                .tooltip(tip(t("Schließen", "Close")))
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
