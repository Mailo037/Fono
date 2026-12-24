//! The settings page: navigation on the left, one topic on the right.
use super::*;
use crate::routing::{DEFAULT_OUTPUT, Endpoint, Group, Kind};

const AUDIO: [Page; 4] = [Page::Mic, Page::Phones, Page::Mix, Page::Sounds];
const APP: [Page; 5] = [Page::Profiles, Page::Look, Page::General, Page::Help, Page::About];

fn device_glyph(device: &Endpoint) -> Glyph {
    match device.kind {
        Kind::Mic => Glyph::Mic,
        Kind::Webcam => Glyph::Webcam,
        Kind::Headset => Glyph::Headset,
        Kind::Speaker => Glyph::Speaker,
        Kind::Display => Glyph::Display,
        Kind::Cable => Glyph::Cable,
        Kind::Virtual => Glyph::App,
    }
}

/// One device or option in a list.
pub(super) fn choice_row(id: impl Into<ElementId>, glyph: Glyph, name: &str, detail: &str, selected: bool) -> Stateful<Div> {
    let mark = icon(glyph, MD, if selected { pal().accent } else { pal().soft }).into_any_element();
    marked_row(id, mark, name, detail, selected)
}

fn marked_row(id: impl Into<ElementId>, mark: AnyElement, name: &str, detail: &str, selected: bool) -> Stateful<Div> {
    row()
        .id(id)
        .h(px(ROW + SMALL))
        .flex_none()
        .gap(px(SM))
        .px(px(XS))
        .rounded(px(RAD_SM))
        .cursor_pointer()
        .when(!selected, |v| v.hover(|v| v.bg(rgb(pal().hover))))
        .text_color(rgb(if selected { pal().text } else { pal().light }))
        .when(selected, |v| v.bg(rgb(pal().active)))
        .child(mark)
        .child(div().flex_1().min_w_0().truncate().child(name.to_owned()))
        .when(!detail.is_empty(), |v| v.child(label(detail.to_owned()).flex_none()))
        .when(selected, |v| v.child(icon(Glyph::Check, TITLE, pal().accent)))
}

/// A heading, one line of help and a box with a line between its rows.
pub(super) fn section(heading: &'static str, hint: &'static str, rows: Vec<AnyElement>) -> Div {
    let mut list = col().p(px(SMALL)).rounded(px(RAD)).bg(rgb(pal().tile));
    for (i, item) in rows.into_iter().enumerate() {
        if i > 0 {
            list = list.child(div().h(px(1.)).flex_none().mx(px(XS)).my(px(2.)).bg(rgb(pal().active)));
        }
        list = list.child(item);
    }
    col()
        .flex_none()
        .gap(px(XS))
        .child(
            col()
                .px(px(SMALL))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(heading))
                .when(!hint.is_empty(), |v| v.child(label(hint))),
        )
        .child(list)
}

fn rows(items: impl IntoIterator<Item = Stateful<Div>>) -> Vec<AnyElement> {
    items.into_iter().map(IntoElement::into_any_element).collect()
}

/// A button at the end of a row.
pub(super) fn action(id: &'static str) -> Stateful<Div> {
    button(id).px(px(SM)).bg(rgb(pal().active))
}

/// A named setting with its control at the end.
pub(super) fn setting(name: impl Into<SharedString>, hint: impl Into<SharedString>, control: impl IntoElement) -> Div {
    let hint = hint.into();
    row()
        .flex_none()
        .h(px(SETTING))
        .justify_between()
        .gap(px(MD))
        .px(px(XS))
        .child(
            col()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(name.into()))
                .when(!hint.is_empty(), |v| v.child(label(hint).truncate())),
        )
        .child(control)
}

pub(super) fn segments(items: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    row().flex_none().p(px(2.)).gap(px(2.)).rounded(px(RAD)).bg(rgb(pal().base)).children(items)
}

pub(super) fn segment(id: &'static str, text: &'static str, selected: bool) -> Stateful<Div> {
    button(id)
        .px(px(SM))
        .rounded(px(RAD_SM))
        .when(selected, |b| b.bg(rgb(pal().active)).text_color(rgb(pal().text)))
        .when(!selected, |b| b.text_color(rgb(pal().soft)))
        .child(text)
}

impl Studio {
    /// The page fills the window below the title bar.
    pub(super) fn settings_page(&self, page: Page, cx: &mut Context<Self>) -> Div {
        let search = !self.settings_query.trim().is_empty();
        let heading = if search { t("Suche", "Search") } else { page.title().1 };
        let devices = !search && matches!(page, Page::Mic | Page::Phones | Page::Mix);
        let body = match page {
            _ if search => self.found_page(cx),
            Page::Mic => self.mic_page(cx),
            Page::Phones => self.phones_page(cx),
            Page::Mix => self.mix_page(cx),
            Page::Sounds => self.sounds_page(cx),
            Page::Profiles => self.profiles_page(cx),
            Page::Look => self.look_page(cx),
            Page::General => self.general_page(cx),
            Page::Help => self.help_page(cx),
            Page::About => self.about_page(cx),
        };
        let field = self.search_field("settings-search", Field::Settings,
            t("Suchen …", "Search …"), cx)
            .flex_none()
            .w_full()
            .bg(rgb(pal().base))
            .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                if std::mem::take(&mut s.settings_searching) {
                    cx.notify();
                }
            }))
            .when(!self.settings_query.is_empty(), |r| r.child(
                square("settings-clear")
                    .tooltip(tip_with(t("Suche leeren", "Clear search"), "Esc"))
                    .size(px(LG - SMALL))
                    .child(icon(Glyph::Close, BODY, pal().soft))
                    .on_click(cx.listener(|s, _, _, cx| {
                        cx.stop_propagation();
                        s.clear_settings_search();
                        cx.notify();
                    }))));
        let guiding = self.guiding();
        let group = |heading: &'static str, pages: &[Page], cx: &mut Context<Self>| {
            col()
                .flex_none()
                .gap(px(2.))
                .child(label(heading).px(px(XS)).pb(px(SMALL)).text_size(px(TINY)))
                .children(pages.iter().map(|&item| {
                    let on = item == page && !search;
                    let (glyph, text) = item.title();
                    let detail = self.nav_detail(item);
                    row()
                        .id(text)
                        .h(px(LG + SM))
                        .flex_none()
                        .gap(px(SM))
                        .px(px(XS))
                        .rounded(px(RAD_SM))
                        .cursor_pointer()
                        .when(on, |v| v.bg(rgb(pal().active)).text_color(rgb(pal().text)))
                        .when(!on, |v| v.text_color(rgb(pal().light)).hover(|v| v.bg(rgb(pal().tile))))
                        .child(icon(glyph, MD, if on { pal().accent } else { pal().soft }))
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .child(div().truncate().when(on, |v| v.font_weight(FontWeight::SEMIBOLD)).child(text))
                                .when_some(detail, |v, detail| {
                                    v.child(label(detail).text_size(px(TINY)).truncate())
                                }),
                        )
                        .on_click(cx.listener(move |s, _, _, cx| s.open_settings(item, cx)))
                }).collect::<Vec<_>>())
        };
        let audio = group("Audio", &AUDIO, cx);
        let app = group("App", &APP, cx);
        row()
            .absolute()
            .inset_0()
            .top(px(HEADER))
            .occlude()
            .items_start()
            .bg(rgb(pal().field))
            .child(
                col()
                    .w(px(SETTINGS_NAV))
                    .h_full()
                    .flex_none()
                    .p(px(SM))
                    .gap(px(SM))
                    .child(field)
                    .child(col().id("settings-nav").flex_1().min_h_0().overflow_y_scroll().gap(px(SM))
                        .child(audio).child(app))
                    .child(
                        button("close-settings")
                            .h(px(LG + SM))
                            .bg(rgb(pal().active))
                            .text_color(rgb(pal().text))
                            .child(if guiding { t("Zurück zur Einrichtung", "Back to setup") } else { t("Fertig", "Done") })
                            .on_click(cx.listener(|s, _, _, cx| s.close_settings(cx))),
                    ),
            )
            .child(
                col()
                    // A new page starts at the top.
                    .id(("settings-body", if search { usize::MAX } else { page as usize }))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .items_center()
                    .bg(rgb(pal().base))
                    .rounded_tl(px(MD))
                    .px(px(LG))
                    .py(px(MD))
                    .child(
                        col()
                            .flex_none()
                            .w_full()
                            .max_w(px(SETTINGS_WIDTH))
                            .gap(px(LG))
                            .child(
                                row()
                                    .h(px(LG + SM))
                                    .flex_none()
                                    .justify_between()
                                    .px(px(SMALL))
                                    .child(title(heading).text_size(px(HEADING)))
                                    .when(devices, |v| v.child(
                                        button("refresh")
                                            .child(icon(Glyph::Reload, TITLE, pal().soft))
                                            .child(t("Geräte neu laden", "Reload devices"))
                                            .on_click(cx.listener(|s, _, _, cx| {
                                                s.refresh();
                                                cx.notify();
                                            })),
                                    )),
                            )
                            .children(body),
                    ),
            )
    }

    fn found_page(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let found = find_settings(&self.settings_query);
        if found.is_empty() {
            return vec![label(t("Nichts gefunden. Probier ein anderes Wort.", "Nothing found. Try another word.")).px(px(SMALL))];
        }
        vec![section(t("Treffer", "Results"), t("Eingabe öffnet den ersten.", "Enter opens the first one."),
            rows(found.into_iter().enumerate().map(|(i, setting)| {
                let place = setting.place;
                let (glyph, page) = match place {
                    Place::Page(page) => page.title(),
                    Place::Voice => (Glyph::Voice, t("Stimme", "Voice")),
                };
                choice_row(("found", i), glyph, setting.name, page, false)
                    .on_click(cx.listener(move |s, _, _, cx| s.open_place(place, cx)))
            })))]
    }

    /// The device in use, so the navigation doubles as an overview.
    fn nav_detail(&self, page: Page) -> Option<String> {
        let mic = || self.devices.mics.iter().find(|d| d.id == self.settings.mic);
        let name = match page {
            Page::Mic => mic().map(Endpoint::short),
            Page::Phones => self.devices.headphones(&self.settings).map(Endpoint::short),
            Page::Mix if self.settings.direct => mic().map(Endpoint::short),
            Page::Mix => self.devices.route(&self.settings).map(Route::name),
            Page::Look => Some(self.settings.look.theme.name()),
            Page::Profiles => Some(self.settings.profiles[self.settings.profile].title()),
            _ => return None,
        };
        Some(name.unwrap_or(t("Gerät fehlt", "Device missing")).to_owned())
    }

    fn empty(&self) -> Stateful<Div> {
        center().id("no-device").h(px(SETTING))
            .child(label(t("Kein aktives Gerät gefunden.", "No active device found.")))
    }

    fn mic_page(&self, cx: &mut Context<Self>) -> Vec<Div> {
        // `choose` counts through all selectable microphones.
        let (real, other): (Vec<_>, Vec<_>) = self.devices.selectable_mics(self.settings.direct)
            .enumerate().partition(|(_, d)| d.physical());
        let list = |list: Vec<(usize, &Endpoint)>, cx: &mut Context<Self>| {
            rows(list.into_iter().map(|(i, d)| {
                choice_row(("mic-option", i), device_glyph(d), d.short(), "", d.id == self.settings.mic)
                    .on_click(cx.listener(move |s, _, _, cx| s.choose(Page::Mic, i, cx)))
            }))
        };
        let mut real = list(real, cx);
        let other = list(other, cx);
        if real.is_empty() && other.is_empty() {
            real.push(self.empty().into_any_element());
        }
        let mut page: Vec<Div> = self.own_switch(Group::Mic, cx).into_iter().collect();
        if !real.is_empty() {
            page.push(section(t("Gerät", "Device"),
                t("Darüber nimmt Fono deine Stimme auf.", "Fono picks up your voice here."), real));
        }
        if !other.is_empty() {
            page.push(section(t("Virtuelle Mikrofone", "Virtual microphones"),
                t("Kommen aus anderen Programmen.", "They come from other programs."), other));
        }
        page.push(section(t("Pegel", "Level"), "", vec![
            setting(t("Lautstärke", "Volume"), t("100 % lässt deine Stimme unverändert.", "100% leaves your voice unchanged."),
                self.slider(Gain::Mic, cx).w(px(SETTINGS_CONTROL)).flex_none()).into_any_element(),
            setting(t("Mikrofon stumm", "Mute microphone"), t("Clips laufen weiter.", "Clips keep playing."),
                toggle("settings-mute", self.muted).on_click(cx.listener(|s, _, _, cx| {
                    s.set_mute(!s.muted);
                    cx.notify();
                }))).into_any_element(),
        ]));
        page
    }

    fn phones_page(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let list = self.phones_list(cx);
        let monitor = self.monitor || self.waiting.monitor;
        let mut page: Vec<Div> = self.own_switch(Group::Phones, cx).into_iter().collect();
        page.extend([
            section(t("Gerät", "Device"),
                t("Hier hörst du Clips, Vorschau und dich selbst.", "You hear clips, previews and yourself here."), list),
            section(t("Mithören", "Monitor"), "", vec![
                setting(t("Eigene Stimme hören", "Hear your own voice"), t("Nur du hörst das.", "Only you hear this."),
                    toggle("settings-monitor", monitor).on_click(cx.listener(|s, _, _, cx| {
                        s.set_monitor(!s.monitor && !s.waiting.monitor, cx);
                        cx.notify();
                    }))).into_any_element(),
                setting(t("Lautstärke", "Volume"), "",
                    self.slider(Gain::Monitor, cx).w(px(SETTINGS_CONTROL)).flex_none()).into_any_element(),
                setting(t("Test", "Test"), t("Spielt einen kurzen Ton nur auf diesem Gerät.", "Plays a short sound on this device only."),
                    action("settings-ping").child(icon(Glyph::Play, SM, pal().text)).child(t("Ping abspielen", "Play ping"))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.test_output();
                            cx.notify();
                        }))).into_any_element(),
            ]),
        ]);
        page
    }

    pub(super) fn phones_list(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.devices.phones.is_empty() {
            return vec![self.empty().into_any_element()];
        }
        // `choose` counts the Windows default as the first one.
        let now = self.devices.phones.iter().find(|d| Some(&d.id) == self.devices.default_output.as_ref());
        let default = choice_row(("phones-option", 0usize), Glyph::Speaker, t("Standardausgabe", "Default output"),
            now.map_or("", Endpoint::short), self.settings.phones == DEFAULT_OUTPUT);
        let devices = self.devices.phones.iter().enumerate().map(|(i, d)| {
            choice_row(("phones-option", i + 1), device_glyph(d), d.short(), "", d.id == self.settings.phones)
        });
        rows(std::iter::once(default).chain(devices).enumerate().map(|(i, row)| {
            row.on_click(cx.listener(move |s, _, _, cx| s.choose(Page::Phones, i, cx)))
        }))
    }

    /// Every microphone in one list. `choose` counts through all of them.
    pub(super) fn mic_list(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut list = rows(self.devices.selectable_mics(self.settings.direct).enumerate().map(|(i, d)| {
            choice_row(("guide-mic", i), device_glyph(d), d.short(), "", d.id == self.settings.mic)
                .on_click(cx.listener(move |s, _, _, cx| s.choose(Page::Mic, i, cx)))
        }));
        if list.is_empty() {
            list.push(self.empty().into_any_element());
        }
        list
    }

    fn mix_page(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let mut mics = rows(self.devices.selectable_mics(true).enumerate().map(|(i, d)| {
            let id = d.id.clone();
            choice_row(("way-mic", i), device_glyph(d), d.short(), "",
                self.settings.direct && d.id == self.settings.mic)
                .on_click(cx.listener(move |s, _, _, cx| s.choose_way(Way::Direct(Some(id.clone())), cx)))
        }));
        if mics.is_empty() {
            mics.push(self.empty().into_any_element());
        }
        let routes = |id: &'static str, list: &[Route], cx: &mut Context<Self>| {
            rows(list.iter().enumerate().map(|(i, r)| {
                // Monitor and previews play there. The mix would feed back.
                let taken = r.capture.is_none() && self.devices.heard_on(&self.settings, &r.render.id);
                let detail = if taken {
                    t("Dein Kopfhörer", "Your headphones")
                } else if r.capture.is_some() {
                    &r.label
                } else {
                    ""
                };
                let selected = !self.settings.direct && self.settings.route.as_ref() == Some(&r.pair());
                let route = r.clone();
                choice_row((id, i), device_glyph(&r.render), r.name(), detail, selected)
                    .when(taken, |v| v.opacity(0.5).cursor_default())
                    .when(!taken, |v| v.on_click(cx.listener(move |s, _, _, cx| {
                        s.choose_way(Way::Route(route.clone()), cx);
                    })))
            }))
        };
        let mut cables = routes("way-cable", &self.devices.routes, cx);
        let outputs = routes("way-output", &self.devices.outputs, cx);
        if cables.is_empty() {
            cables.push(setting(t("Kein Kabel gefunden", "No cable found"),
                t("VB-CABLE ist kostenlos.", "VB-CABLE is free."), self.cable_download(cx)).into_any_element());
        } else if self.cable_chosen() {
            cables.push(setting(t("Discord-Automatik", "Discord auto"),
                t("Mix starten, wenn Discord den Eingang nutzt.", "Start the mix when Discord uses the input."),
                toggle("auto", self.settings.auto_discord)
                    .on_click(cx.listener(|s, _, _, cx| s.toggle_discord(cx)))).into_any_element());
        }
        let mut page = vec![
            section(t("Virtuelles Kabel", "Virtual cable"),
                t("Wähle in Discord oder im Spiel dasselbe Kabel als Eingang.", "Choose the same cable as input in Discord or your game."),
                cables),
            section(t("Direkt ins Mikrofon", "Straight into the mic"),
                t("Du behältst dein Mikrofon in Discord. Braucht Equalizer APO.", "You keep your microphone in Discord. Needs Equalizer APO."),
                mics),
        ];
        if !outputs.is_empty() {
            page.push(section(t("Andere Ausgänge", "Other outputs"),
                t("Spielt den Mix nur ab. Discord kann ihn dort nicht als Eingang wählen.", "Only plays the mix. Discord cannot choose it as an input there."),
                outputs));
        }
        page
    }

    fn sounds_page(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let choices = [
            (Playback::Replace, Glyph::Play, t("Vorherigen Sound stoppen und neuen abspielen", "Stop the previous sound and play the new one")),
            (Playback::Overlay, Glyph::Plus, t("Neuen Sound über den anderen abspielen", "Play the new sound over the other")),
            (Playback::Stop, Glyph::Stop, t("Aktuellen Sound stoppen", "Stop the current sound")),
        ];
        let mut sounds = self.pads.iter().map(|pad| {
            let id = pad.id;
            let playing = self.engine.as_ref().is_some_and(|e| e.controls.progress(id).is_some());
            let title = pad.title().to_owned();
            row()
                .flex_none()
                .h(px(ROW + SMALL))
                .gap(px(XS))
                .px(px(XS))
                .child(center().id(("sound-play", id)).size(px(LG)).flex_none().rounded(px(RAD_SM)).cursor_pointer()
                    .hover(|v| v.bg(rgb(pal().track)))
                    .tooltip(tip(if playing { t("Stoppen", "Stop") } else { t("Abspielen", "Play") }))
                    .child(icon(if playing { Glyph::Stop } else { Glyph::Play }, SM,
                        if playing { pal().accent } else { pal().light }))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if playing {
                            if let Some(engine) = &s.engine {
                                engine.controls.stop_clip(id);
                            }
                            cx.notify();
                        } else {
                            s.trigger(id, cx);
                        }
                    })))
                .child(div().id(("sound-name", id)).flex_1().min_w_0().truncate()
                    .when(title.chars().count() > 34, |v| v.tooltip(tip(title.clone())))
                    .child(title))
                .child(self.slider(Gain::Clip(id), cx).w(px(SETTINGS_CONTROL)).flex_none())
                .into_any_element()
        }).collect::<Vec<_>>();
        if sounds.is_empty() {
            sounds.push(center().h(px(SETTING)).child(label(t("Keine Sounds im Profil.", "No sounds in this profile.")))
                .into_any_element());
        }
        vec![
            section(t("Abspielverhalten", "Playback behavior"),
                t("Verhalten beim Klick auf einen Sound", "What happens when you click a sound"),
                rows(choices.into_iter().enumerate().map(|(i, (mode, glyph, text))| {
                    choice_row(("playback-choice", i), glyph, text, "", self.settings.playback == mode)
                        .on_click(cx.listener(move |s, _, _, cx| s.set_playback(mode, cx)))
                }))),
            section(t("Pegel", "Level"), "", vec![
                setting(t("Lautstärke aller Clips", "Volume of all clips"), "",
                    self.slider(Gain::Board, cx).w(px(SETTINGS_CONTROL)).flex_none()).into_any_element(),
            ]),
            section(t("Einzelne Sounds", "Single sounds"),
                t("Gilt zusätzlich zur Lautstärke aller Clips, auch während ein Sound läuft.",
                  "On top of the volume of all clips, also while a sound plays."), sounds),
        ]
    }

    fn profiles_page(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let count = self.settings.profiles.len();
        let full = count >= MAX_PROFILES;
        let list = self.settings.profiles.iter().enumerate().map(|(i, profile)| {
            let on = i == self.settings.profile;
            if self.field() == Some(Field::Name(Named::Profile(i))) {
                return self.name_editor(Named::Profile(i), profile.title(), &profile.icon, cx).into_any_element();
            }
            // The entry of the profile in use is only updated on saving.
            let files = if on { &self.settings.files } else { &profile.files };
            let mut detail = match files.len() {
                0 => vec![],
                1 => vec![t("1 eigener Sound", "1 own sound").to_owned()],
                n => vec![format!("{n} {}", t("eigene Sounds", "own sounds"))],
            };
            for (group, name) in [
                (Group::Mic, t("Mikrofon", "Microphone")),
                (Group::Phones, t("Kopfhörer", "Headphones")),
                (Group::Voice, t("Stimme", "Voice")),
                (Group::Look, t("Farben", "Colours")),
            ] {
                if profile.owns(group) {
                    detail.push(name.to_owned());
                }
            }
            let detail = detail.join(" · ");
            // The buttons lie inside the row, so its background runs through.
            // Their clicks must not reach it.
            let tool = |id: &'static str, glyph| {
                center().id((id, i)).size(px(BUTTON)).flex_none().rounded(px(RAD_SM)).cursor_pointer()
                    .hover(|v| v.bg(rgb(pal().track)))
                    .child(icon(glyph, TITLE, if on { pal().light } else { pal().soft }))
            };
            marked_row(("profile", i),
                profile_icon(&profile.icon, MD, if on { pal().accent } else { pal().soft }),
                profile.title(), &detail, on)
                .pr(px(SMALL))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.finish_naming(true);
                    s.switch_profile(i, cx);
                }))
                .child(row().flex_none().gap(px(2.))
                    .map(|r| if self.dropping == Some(Named::Profile(i)) {
                        r.child(button("drop-cancel").child(t("Behalten", "Keep"))
                            .on_click(cx.listener(|s, _, _, cx| {
                                cx.stop_propagation();
                                s.dropping = None;
                                cx.notify();
                            })))
                        .child(button("drop-confirm").tooltip(tip_with(t("Bestätigen", "Confirm"), t("Eingabe", "Enter"))).text_color(rgb(pal().danger)).bg(rgb(pal().base))
                            .child(t("Löschen", "Delete"))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                cx.stop_propagation();
                                s.delete_profile(i, cx);
                            })))
                    } else {
                        r.child(tool("profile-name", Glyph::Edit).tooltip(tip(t("Name und Icon ändern", "Change name and icon"))).on_click(cx.listener(move |s, _, _, cx| {
                            cx.stop_propagation();
                            s.finish_naming(true);
                            s.dropping = None;
                            let name = s.settings.profiles[i].title().chars().take(NAME_LENGTH).collect();
                        s.start_typing(Named::Profile(i), name);
                            cx.notify();
                        })))
                        .when(!full, |r| r.child(tool("profile-copy", Glyph::Copy).tooltip(tip(t("Profil kopieren", "Copy profile")))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                cx.stop_propagation();
                                s.add_profile(Some(i), cx);
                            }))))
                        .when(count > 1, |r| r.child(tool("profile-drop", Glyph::Trash).tooltip(tip(t("Profil löschen", "Delete profile")))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                cx.stop_propagation();
                                s.delete_profile(i, cx);
                            }))))
                    }))
                .into_any_element()
        }).collect();
        vec![
            section(t("Deine Profile", "Your profiles"),
                t("Jedes hat eigene Sounds und Kürzel. Mikrofon, Kopfhörer, Stimme und Farben können abweichen.",
                  "Each has its own sounds and shortcuts. Microphone, headphones, voice and colours may differ."), list),
            section(t("Neu", "New"), "", vec![
                setting(t("Neues Profil", "New profile"),
                    if full {
                        t("Mehr als 10 Profile gehen nicht.", "10 profiles are the limit.")
                    } else {
                        t("Startet mit den Standardsounds und deinen Standardwerten.", "Starts with the default sounds and your standard values.")
                    },
                    action("profile-new").child(icon(Glyph::Plus, TITLE, pal().text)).child(t("Anlegen", "Create"))
                        .when(full, |b| b.opacity(0.5))
                        .on_click(cx.listener(|s, _, _, cx| s.add_profile(None, cx)))).into_any_element(),
            ]),
            label(t("Umschalten geht auch oben in der Leiste oder mit Strg+Tab.",
                    "You can also switch in the title bar or with Ctrl+Tab.")).px(px(SMALL)),
        ]
    }

    /// Name and icon of a profile or voice. An icon applies at once.
    pub(super) fn name_editor(&self, what: Named, old: &str, mark: &Icon, cx: &mut Context<Self>) -> Div {
        let current = match mark {
            Icon::Person => SYMBOLS[0].0,
            Icon::Symbol(name) => name,
            Icon::Image(_) => "",
        };
        let picture = matches!(mark, Icon::Image(_));
        let symbols = SYMBOLS.iter().enumerate().map(|(i, &(symbol, glyph))| {
            let on = symbol == current;
            center()
                .id(("symbol", i))
                .size(px(ROW))
                .flex_none()
                .rounded(px(RAD_SM))
                .cursor_pointer()
                .when(on, |v| v.bg(rgb(pal().accent)))
                .when(!on, |v| v.hover(|v| v.bg(rgb(pal().active))))
                .child(icon(glyph, MD, if on { pal().ink } else { pal().light }))
                .on_click(cx.listener(move |s, _, _, cx| s.set_icon(what, Icon::Symbol(symbol.into()), cx)))
        }).collect::<Vec<_>>();
        col()
            .flex_none()
            .gap(px(XS))
            .pb(px(SMALL))
            .child(self.name_field(old, mark, cx))
            .child(row().flex_wrap().gap(px(2.)).px(px(2.)).children(symbols)
                .child(button("own-picture").tooltip(tip(t("PNG, JPG oder WebP", "PNG, JPG or WebP"))).h(px(ROW)).ml(px(SMALL)).rounded(px(RAD_SM))
                    .when(picture, |b| b.text_color(rgb(pal().text)))
                    .bg(rgb(if picture { pal().active } else { pal().base }))
                    .child(icon(Glyph::Picture, MD, if picture { pal().accent } else { pal().light }))
                    .child(t("Eigenes Bild …", "Own picture …"))
                    .on_click(cx.listener(move |s, _, _, cx| s.choose_picture(what, cx)))))
    }

    /// The name while it is being typed, with the button in the same field.
    fn name_field(&self, old: &str, mark: &Icon, cx: &mut Context<Self>) -> Div {
        row()
            .relative()
            .flex_none()
            .h(px(ROW + SMALL))
            .gap(px(SM))
            .pl(px(XS))
            .pr(px(3.))
            .rounded(px(RAD_SM))
            .bg(rgb(pal().base))
            .child(profile_icon(mark, MD, pal().accent))
            .child(self.text_area(old.to_owned(), cx))
            .child(action("name-save").tooltip(tip_with(t("Name übernehmen", "Keep this name"), t("Eingabe", "Enter"))).rounded(px(RAD_SM)).text_color(rgb(pal().text))
                .child(t("Fertig", "Done")).on_click(cx.listener(|s, _, _, cx| {
                    s.finish_naming(true);
                    cx.notify();
                })))
    }

    /// Lets the profile in use differ from the standard in one group. With a
    /// single profile there is nothing to differ from.
    pub(super) fn own_switch(&self, group: Group, cx: &mut Context<Self>) -> Option<Div> {
        let own = self.settings.owns(group);
        if self.settings.profiles.len() < 2 && !own {
            return None;
        }
        let profile = self.settings.profiles[self.settings.profile].title();
        let name = if crate::lang::english() {
            format!("Own values for “{profile}”")
        } else {
            format!("Eigene Werte für „{profile}“")
        };
        let hint = if own {
            t("Änderungen gelten nur für dieses Profil.", "Changes apply to this profile only.")
        } else {
            t("Aus: Änderungen gelten als Standard für alle Profile.", "Off: changes are the standard for all profiles.")
        };
        Some(col().flex_none().px(px(SMALL)).rounded(px(RAD)).bg(rgb(pal().tile)).child(
            setting(name, hint, toggle("own-values", own)
                .on_click(cx.listener(move |s, _, _, cx| s.set_own(group, !own, cx))))))
    }

    /// Shows the accent colour as a code. A click lets the user type another.
    fn hex_field(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let typed = self.naming.as_ref().filter(|(what, _)| *what == Named::Hex).map(|(_, text)| text);
        let now = self.accent_code();
        let shown = typed.map_or(Some(now), |text| parse_hex(text));
        let field = row()
            .id("hex")
            .relative()
            .flex_none()
            .w(px(HEX_WIDTH))
            .h(px(ROW))
            .gap(px(XS))
            .px(px(XXS))
            .rounded(px(RAD_SM))
            .bg(rgb(pal().base))
            .cursor_text()
            .font_family(MONO)
            .text_size(px(LABEL))
            .child(div().size(px(MD)).flex_none().rounded(px(SMALL)).bg(rgb(shown.unwrap_or(pal().track))));
        if typed.is_some() {
            field
                .child(self.text_area("#7FC4FF", cx))
                .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                    s.finish_naming(true);
                    cx.notify();
                }))
        } else {
            field
                .tooltip(tip(t("Anklicken und Code eingeben oder einfügen", "Click, then type or paste a code")))
                .hover(|v| v.bg(rgb(pal().hover)))
                .child(format!("#{now:06X}"))
                .on_click(cx.listener(move |s, _, window, cx| {
                    window.focus(&s.focus, cx);
                    s.message = None;
                    s.start_typing(Named::Hex, format!("#{now:06X}"));
                    cx.notify();
                }))
        }
    }

    fn look_page(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let look = self.settings.look;
        let themes = |light: bool, cx: &mut Context<Self>| {
            row().flex_wrap().gap(px(SMALL)).children(THEMES.into_iter().enumerate()
                .filter(|(_, theme)| theme.light() == light).map(|(i, theme)| {
                    let on = theme == look.theme;
                    let p = palette(Look { theme, ..look });
                    let bar = |width: f32, color: u32| div().w(px(width)).h(px(XXS)).rounded_full().bg(rgb(color));
                    col()
                        .id(("theme", i))
                        .p(px(SMALL))
                        .gap(px(SMALL))
                        .rounded(px(RAD_SM))
                        .cursor_pointer()
                        .when(on, |v| v.bg(rgb(pal().active)))
                        .when(!on, |v| v.hover(|v| v.bg(rgb(pal().hover))))
                        // A tiny Fono in the colours of the theme.
                        .child(row().w(px(SWATCH.0 - 2. * SMALL)).h(px(SWATCH.1)).p(px(SMALL)).gap(px(SMALL))
                            .rounded(px(RAD_SM)).bg(rgb(p.base))
                            .child(div().w(px(LG)).h_full().rounded(px(SMALL)).bg(rgb(p.field)))
                            .child(col().flex_1().h_full().p(px(XXS)).justify_between().rounded(px(SMALL)).bg(rgb(p.tile))
                                .child(bar(28., p.text)).child(bar(20., p.soft)).child(bar(36., p.accent))))
                        .child(row().px(px(SMALL)).gap(px(SMALL)).text_size(px(LABEL))
                            .text_color(rgb(if on { pal().text } else { pal().light }))
                            .child(div().flex_1().truncate().child(theme.name()))
                            .when(on, |v| v.child(icon(Glyph::Check, SM, pal().accent))))
                        .on_click(cx.listener(move |s, _, _, cx| s.set_look(Look { theme, ..s.settings.look }, cx)))
                })).into_any_element()
        };
        let accents = [
            (Accent::Neutral, t("Neutral", "Neutral")),
            (Accent::Hue(25), t("Rot", "Red")),
            (Accent::Hue(55), "Orange"),
            (Accent::Hue(90), t("Gelb", "Yellow")),
            (Accent::Hue(130), t("Limette", "Lime")),
            (Accent::Hue(155), t("Grün", "Green")),
            (Accent::Hue(195), t("Türkis", "Teal")),
            (Accent::Hue(250), t("Blau", "Blue")),
            (Accent::Hue(295), t("Lila", "Violet")),
            (Accent::Hue(345), "Pink"),
        ];
        let swatches = row().flex_wrap().gap(px(XS)).p(px(XS)).children(accents.into_iter().enumerate().map(|(i, (accent, name))| {
            let p = palette(Look { accent, ..look });
            center()
                .id(("accent", i))
                .tooltip(tip(name))
                .size(px(ROW))
                .rounded(px(RAD_SM))
                .cursor_pointer()
                .bg(rgb(p.accent))
                .hover(|v| v.opacity(0.8))
                .when(accent == look.accent, |v| v.child(icon(Glyph::Check, MD, p.ink)))
                .on_click(cx.listener(move |s, _, _, cx| s.set_look(Look { accent, ..s.settings.look }, cx)))
        })).into_any_element();
        let mut page: Vec<Div> = self.own_switch(Group::Look, cx).into_iter().collect();
        page.extend([
            section(t("Dunkle Themen", "Dark themes"), "", vec![themes(false, cx)]),
            section(t("Helle Themen", "Light themes"), "", vec![themes(true, cx)]),
            section(t("Akzentfarbe", "Accent colour"),
                t("Für Regler, Schalter, Pegel und den Mix-Knopf.", "For faders, switches, levels and the mix button."), vec![
                swatches,
                setting(t("Eigene Farbe", "Own colour"), t("Zieh den Regler auf deinen Farbton.", "Drag to the hue you like."),
                    self.slider(Gain::Hue, cx).w(px(SETTINGS_CONTROL)).flex_none()).into_any_element(),
                setting(t("Hex-Code", "Hex code"),
                    t("Schlecht sichtbare Farben passt Fono leicht an.", "Fono adjusts colours that are hard to see."),
                    self.hex_field(cx)).into_any_element(),
            ]),
        ]);
        page
    }

    fn general_page(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let english = crate::lang::english();
        vec![
            section(t("Sprache", "Language"), "", vec![
                setting(t("Sprache der App", "App language"), "", segments([
                    segment("lang-de", "Deutsch", !english)
                        .on_click(cx.listener(|s, _, _, cx| s.set_english(false, cx))),
                    segment("lang-en", "English", english)
                        .on_click(cx.listener(|s, _, _, cx| s.set_english(true, cx))),
                ])).into_any_element(),
            ]),
            section(t("Start und Fenster", "Start and window"), "", vec![
                setting(t("Bei der Anmeldung starten", "Start when I sign in"),
                    match self.autostart {
                        autostart::State::Other => t("Windows startet gerade eine andere Fono-Version. Einschalten ersetzt sie.",
                            "Windows now starts another Fono version. Turning this on replaces it."),
                        _ => t("Fono startet minimiert mit Windows.", "Fono starts minimised with Windows."),
                    },
                    toggle("autostart", self.autostart == autostart::State::On).on_click(cx.listener(|s, _, _, cx| {
                        s.set_autostart(s.autostart != autostart::State::On, cx);
                    }))).into_any_element(),
                setting(t("Beim Schließen weiterlaufen", "Keep running when closed"),
                    t("Fono bleibt neben der Uhr. Beenden geht dort per Rechtsklick.", "Fono stays next to the clock. Right-click it there to quit."),
                    toggle("background", self.settings.background)
                        .on_click(cx.listener(|s, _, _, cx| s.set_background(!s.settings.background, cx)))).into_any_element(),
            ]),
        ]
    }

    fn help_page(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let mark = || icon(Glyph::Help, MD, pal().soft).mt(px(1.));
        let keys = |keys: &'static str, text: &'static str| {
            row().h(px(ROW + SMALL)).px(px(XS)).flex_none().justify_between()
                .child(text)
                .child(div().px(px(XXS)).rounded(px(SMALL)).bg(rgb(pal().active))
                    .font_family(MONO).text_size(px(TINY)).text_color(rgb(pal().light)).child(keys))
                .into_any_element()
        };
        vec![
            section(t("Einrichtung", "Setup"), "", vec![
                setting(t("Schritt für Schritt einrichten", "Set up step by step"),
                    t("Kopfhörer, Mikrofon und Discord mit Test.", "Headphones, microphone and Discord, with tests."),
                    action("run-guide").child(icon(Glyph::Play, SM, pal().text)).child(t("Starten", "Start"))
                        .on_click(cx.listener(|s, _, _, cx| {
                            if s.live() || s.settings.manual_live {
                                s.message = Some(t("Beende zuerst den Anruf und stoppe den Mix.",
                                    "End your call and stop the mix first.").into());
                                cx.notify();
                            } else {
                                s.close_settings(cx);
                                s.go_to(Step::Welcome, cx);
                            }
                        }))).into_any_element(),
            ]),
            section(t("Installiert", "Installed"),
                t("Eins von beiden reicht. Den Weg wählst du unter Mix-Ausgang.", "One of the two is enough. Choose the way under Mix output."), vec![
                setting(t("Virtuelles Kabel", "Virtual cable"), if self.devices.routes.is_empty() {
                    t("Nicht gefunden.", "Not found.").to_owned()
                } else {
                    self.devices.routes.iter().map(|r| r.label.as_str()).collect::<Vec<_>>().join(", ")
                }, if self.devices.routes.is_empty() {
                    self.cable_download(cx).into_any_element()
                } else {
                    icon(Glyph::Check, MD, pal().accent).into_any_element()
                }).into_any_element(),
                setting("Equalizer APO", match &self.report {
                    None => t("Wird geprüft …", "Checking …"),
                    Some(report) if report.apo => t("Für den direkten Weg ins Mikrofon.", "For the direct way into the mic."),
                    Some(_) => t("Nicht gefunden.", "Not found."),
                }, match &self.report {
                    Some(report) if report.apo => icon(Glyph::Check, MD, pal().accent).into_any_element(),
                    Some(_) => self.apo_download(cx).into_any_element(),
                    None => div().into_any_element(),
                }).into_any_element(),
            ]),
            section(t("So hört dich Discord", "How Discord hears you"),
                if self.settings.direct {
                    t("Für deinen Weg: direkt ins Mikrofon.", "For your way: straight into the mic.")
                } else {
                    t("Für deinen Weg: virtuelles Kabel.", "For your way: virtual cable.")
                }, self.route_steps(cx)),
            section(t("Wenn etwas nicht klappt", "If something does not work"), "", vec![
                guide::note(mark(), t("Nur du hörst die Sounds?", "Only you can hear the sounds?"),
                    t("Läuft der Mix? Ist in Discord dasselbe Gerät gewählt? Beim direkten Weg müssen in Windows die Audioverbesserungen für das Mikrofon an sein.",
                      "Is the mix running? Is the same device chosen in Discord? For the direct way, audio enhancements must be on for the mic in Windows.")).into_any_element(),
                guide::note(mark(), t("Niemand hört den Marktplatz?", "Nobody hears the Market?"),
                    t("Das Vorhören läuft nur auf deinem Kopfhörer. Füg den Sound zum Board hinzu.",
                      "Previews only play on your headphones. Add the sound to the board.")).into_any_element(),
                guide::note(mark(), t("Wörter werden abgeschnitten?", "Words are cut off?"),
                    t("Dreh das Gate herunter und schalte die Rauschunterdrückung in Discord testweise aus.",
                      "Turn the gate down and try switching off noise suppression in Discord.")).into_any_element(),
            ]),
            section(t("Tasten im Fono-Fenster", "Keys in the Fono window"), "", vec![
                keys("1–9", t("Sound abspielen", "Play a sound")),
                keys("Esc", t("Alle Sounds stoppen", "Stop all sounds")),
                keys(t("Strg+F", "Ctrl+F"), t("Suchen", "Search")),
                keys(t("Strg+V", "Ctrl+V"), t("Dateien oder Link einfügen", "Paste files or a link")),
                keys(t("Strg+Tab", "Ctrl+Tab"), t("Nächstes Profil", "Next profile")),
            ]),
        ]
    }

    fn about_page(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let detail = |name: &'static str, value: &'static str| {
            row().h(px(ROW + SMALL)).px(px(XS)).flex_none()
                .justify_between()
                .child(name)
                .child(div().text_color(rgb(pal().light)).child(value))
                .into_any_element()
        };
        let checking = matches!(self.update_status, UpdateStatus::Checking);
        let status = match &self.update_status {
            UpdateStatus::Idle => t("Noch nicht geprüft.", "Not checked yet.").to_string(),
            UpdateStatus::Checking => t("Suche nach Updates …", "Checking for updates …").to_string(),
            UpdateStatus::NoUpdate => t("Kein Update verfügbar.", "No update available.").to_string(),
            UpdateStatus::Failed => t("Prüfung fehlgeschlagen. Bitte erneut versuchen.",
                                      "Update check failed. Try again.").to_string(),
            UpdateStatus::Available(version) => format!("Fono {version} {}", t("ist verfügbar.", "is available.")),
        };
        vec![
            row().flex_none().gap(px(SM)).px(px(SMALL))
                .child(app_icon(LG + MD))
                .child(col().child(title("Fono")).child(label(t("Mikrofon, Stimmeffekte und Soundboard für Windows",
                    "Microphone, voice effects and soundboard for Windows")))),
            section(t("Updates", "Updates"), "", vec![
                row().h(px(SETTING)).px(px(XS)).gap(px(XS)).flex_none()
                    .child(div().flex_1().min_w_0().truncate().child(status))
                    .child(action("check-updates")
                        .child(icon(Glyph::Reload, TITLE, if checking { pal().soft } else { pal().accent }))
                        .child(t("Nach Updates suchen", "Check for updates"))
                        .when(!checking, |b| b.on_click(cx.listener(|s, _, _, cx| s.check_updates(cx)))))
                    .when(!checking && self.update.is_some(), |v| v.child(
                        // `button` already has a hover colour, and GPUI allows only one.
                        center().id("info-install").flex_none().h(px(BUTTON)).px(px(SM)).rounded(px(RAD)).cursor_pointer()
                            .text_size(px(LABEL)).bg(rgb(pal().accent)).text_color(rgb(pal().ink))
                            .hover(|b| b.bg(rgb(pal().accent_hover)))
                            .child(t("Installieren und neu starten", "Install and restart"))
                            .on_click(cx.listener(|s, _, _, cx| s.install_update(cx)))))
                    .into_any_element(),
            ]),
            section(t("Projekt", "Project"), "", vec![
                setting("GitHub", t("Quellcode, neue Versionen und Fehler melden.", "Source code, releases and bug reports."),
                    action("github").tooltip(tip("github.com/Mailo037/Fono"))
                        .child(icon(Glyph::Link, TITLE, pal().accent))
                        .child(t("Auf GitHub öffnen ↗", "Open on GitHub ↗"))
                        .on_click(cx.listener(|_, _, _, cx| cx.open_url("https://github.com/Mailo037/Fono")))).into_any_element(),
            ]),
            section(t("Details", "Details"), "", vec![
                detail(t("Version", "Version"), env!("CARGO_PKG_VERSION")),
                detail(t("Build", "Build"), if cfg!(debug_assertions) {
                    t("Entwicklung", "Development")
                } else { t("Release", "Release") }),
                detail(t("Audioweg", "Audio route"), if self.settings.direct {
                    t("Direkt über Mikrofon", "Direct via mic")
                } else if self.cable_chosen() {
                    t("Virtuelles Kabel", "Virtual cable")
                } else { t("Eigener Ausgang", "Other output") }),
            ]),
        ]
    }
}
