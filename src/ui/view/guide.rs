//! The setup: one full page per step, with the steps on the left.
use super::{settings::*, *};

const STEPS: [Step; 5] = [Step::Welcome, Step::Headphones, Step::Microphone, Step::Discord, Step::Ready];

/// A short text with something in front of it. Grows with the text.
pub(super) fn note(mark: impl IntoElement, heading: impl Into<SharedString>, text: impl Into<SharedString>) -> Div {
    row()
        .flex_none()
        .items_start()
        .gap(px(SM))
        .p(px(XS))
        .child(mark)
        .child(
            col()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(div().child(heading.into()))
                .child(label(text.into())),
        )
}

pub(super) fn number(n: usize) -> Div {
    center()
        .size(px(KEY))
        .flex_none()
        .rounded(px(RAD_SM))
        .bg(rgb(pal().active))
        .font_family(MONO)
        .text_size(px(TINY))
        .child(n.to_string())
}

/// The one button that moves on.
pub(super) fn primary(id: &'static str) -> Stateful<Div> {
    center()
        .id(id)
        .flex_none()
        .gap(px(XXS))
        .h(px(ROW + SMALL))
        .px(px(MD))
        .rounded(px(RAD))
        .cursor_pointer()
        .text_size(px(LABEL))
        .font_weight(FontWeight::SEMIBOLD)
        .bg(rgb(pal().accent))
        .text_color(rgb(pal().ink))
        .hover(|b| b.bg(rgb(pal().accent_hover)))
        .active(|b| b.opacity(0.75))
}

impl Step {
    fn title(self) -> &'static str {
        match self {
            Self::Welcome => t("Willkommen", "Welcome"),
            Self::Headphones => t("Kopfhörer", "Headphones"),
            Self::Microphone => t("Mikrofon", "Microphone"),
            Self::Discord => "Discord",
            Self::Ready => t("Fertig", "Ready"),
        }
    }
}

impl Studio {
    pub(super) fn guide_page(&self, step: Step, cx: &mut Context<Self>) -> Div {
        let (heading, hint, body) = match step {
            Step::Welcome => (
                t("Willkommen bei Fono", "Welcome to Fono"),
                t("In drei Schritten ist alles bereit. Du kannst jederzeit überspringen.",
                  "Three steps and everything is ready. You can skip at any time."),
                self.guide_welcome(cx),
            ),
            Step::Headphones => (
                t("Wo möchtest du etwas hören?", "Where do you want to listen?"),
                t("Stell die Kopfhörer erst leise und spiel dann den Ping ab.",
                  "Turn your headphones down first, then play the ping."),
                self.guide_phones(cx),
            ),
            Step::Microphone => (
                t("Womit sprichst du?", "What do you speak into?"),
                t("Starte den Test und sag etwas. Du solltest dich selbst hören.",
                  "Start the test and say something. You should hear yourself."),
                self.guide_mic(cx),
            ),
            Step::Discord => (
                t("Wie kommt der Mix zu Discord?", "How does the mix reach Discord?"),
                t("Wähle einen Weg. Du kannst ihn später in den Einstellungen ändern.",
                  "Choose a way. You can change it in the settings later."),
                self.guide_discord(cx),
            ),
            Step::Ready => (
                t("Alles bereit", "You are all set"),
                t("Noch drei Dinge, die gut zu wissen sind.", "Three more things that are good to know."),
                self.guide_ready(),
            ),
        };
        let now = step as usize;
        let rail = STEPS.into_iter().enumerate().map(|(i, item)| {
            let (on, done) = (i == now, i < now);
            row()
                .id(("step", i))
                .h(px(LG + SM))
                .flex_none()
                .gap(px(SM))
                .px(px(XS))
                .rounded(px(RAD_SM))
                .when(on, |v| v.bg(rgb(pal().active)).font_weight(FontWeight::SEMIBOLD))
                .text_color(rgb(if on { pal().text } else if done { pal().light } else { pal().soft }))
                .child(if done {
                    center().size(px(KEY)).flex_none().child(icon(Glyph::Check, TITLE, pal().accent))
                } else {
                    number(i + 1).when(on, |v| v.bg(rgb(pal().accent)).text_color(rgb(pal().ink)))
                })
                .child(div().truncate().child(item.title()))
                // Only back. What lies ahead builds on the steps before.
                .when(done, |v| v.cursor_pointer().hover(|v| v.bg(rgb(pal().tile)))
                    .on_click(cx.listener(move |s, _, _, cx| s.go_to(item, cx))))
        }).collect::<Vec<_>>();
        let last = step == Step::Ready;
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
                    .gap(px(2.))
                    .children(rail)
                    .child(div().flex_1())
                    .when(!last, |v| v.child(
                        button("skip-guide")
                            .tooltip(tip_with(t("Später unter Einstellungen → Hilfe", "Later under Settings → Help"), "Esc"))
                            .h(px(LG + SM))
                            .child(t("Einrichtung überspringen", "Skip setup"))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.close_panel();
                                cx.notify();
                            })),
                    )),
            )
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .bg(rgb(pal().base))
                    .rounded_tl(px(MD))
                    .child(
                        col()
                            .id(("guide-body", now))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .items_center()
                            .px(px(LG))
                            .py(px(LG))
                            .child(
                                col()
                                    .flex_none()
                                    .w_full()
                                    .max_w(px(GUIDE_WIDTH))
                                    .gap(px(LG))
                                    .child(col().px(px(SMALL)).gap(px(SMALL))
                                        .child(title(heading).text_size(px(HEADING)))
                                        .child(div().text_color(rgb(pal().light)).child(hint)))
                                    .children(body),
                            ),
                    )
                    .child(
                        center().flex_none().px(px(LG)).py(px(SM)).child(
                            row()
                                .w_full()
                                .max_w(px(GUIDE_WIDTH))
                                .justify_between()
                                .child(if now > 0 {
                                    button("guide-back").h(px(ROW + SMALL)).px(px(SM)).bg(rgb(pal().tile))
                                        .child(icon(Glyph::Back, TITLE, pal().light))
                                        .child(t("Zurück", "Back"))
                                        .on_click(cx.listener(move |s, _, _, cx| s.go_to(STEPS[now - 1], cx)))
                                        .into_any_element()
                                } else {
                                    div().into_any_element()
                                })
                                .child(primary("guide-next")
                                    .tooltip(tip_with(if last { t("Einrichtung schließen", "Close the setup") }
                                        else { t("Nächster Schritt", "Next step") }, t("Eingabe", "Enter")))
                                    .child(match step {
                                        Step::Welcome => t("Los geht’s", "Get started"),
                                        Step::Ready => t("Zum Soundboard", "Open soundboard"),
                                        _ => t("Weiter", "Continue"),
                                    })
                                    .on_click(cx.listener(|s, _, _, cx| s.next_step(cx)))),
                        ),
                    ),
            )
    }

    fn guide_welcome(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let english = crate::lang::english();
        let mark = |glyph| icon(glyph, MD, pal().accent).mt(px(1.));
        vec![
            section(t("Das kann Fono", "What Fono does"), "", vec![
                note(mark(Glyph::Board), "Soundboard",
                    t("Spielt Sounds für dich und für alle im Anruf.", "Plays sounds for you and everyone in the call.")).into_any_element(),
                note(mark(Glyph::Voice), t("Stimme", "Voice"),
                    t("Verändert deine Stimme und dämpft Störgeräusche.", "Changes your voice and dampens noise.")).into_any_element(),
                note(mark(Glyph::Profile), t("Profile", "Profiles"),
                    t("Eigene Sounds, Stimme und Farben für jeden Anlass.", "Own sounds, voice and colours for every occasion.")).into_any_element(),
            ]),
            section(t("Sprache", "Language"), "", vec![
                setting(t("Sprache der App", "App language"), "", segments([
                    segment("lang-de", "Deutsch", !english)
                        .on_click(cx.listener(|s, _, _, cx| s.set_english(false, cx))),
                    segment("lang-en", "English", english)
                        .on_click(cx.listener(|s, _, _, cx| s.set_english(true, cx))),
                ])).into_any_element(),
            ]),
        ]
    }

    fn guide_phones(&self, cx: &mut Context<Self>) -> Vec<Div> {
        vec![
            section(t("Dein Kopfhörer", "Your headphones"), "", self.phones_list(cx)),
            section(t("Test", "Test"), "", vec![
                setting(t("Hörst du den Ping?", "Do you hear the ping?"),
                    t("Er spielt nur auf diesem Gerät.", "It only plays on this device."),
                    action("guide-ping").child(icon(Glyph::Play, SM, pal().text)).child(t("Ping abspielen", "Play ping"))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.test_output();
                            cx.notify();
                        }))).into_any_element(),
                setting(t("Lautstärke", "Volume"), t("Für Ping und Sounds.", "For the ping and sounds."),
                    self.slider(Gain::Board, cx).w(px(SETTINGS_CONTROL)).flex_none()).into_any_element(),
            ]),
        ]
    }

    fn guide_mic(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let testing = self.test_monitor;
        vec![
            section(t("Dein Mikrofon", "Your microphone"), "", self.mic_list(cx)),
            section(t("Test", "Test"), "", vec![
                setting(t("Hörst du dich?", "Do you hear yourself?"),
                    if self.muted {
                        t("Dein Mikrofon ist in Fono stummgeschaltet.", "Your mic is muted in Fono.")
                    } else {
                        t("Setz dafür die Kopfhörer auf.", "Put your headphones on for this.")
                    },
                    action("guide-voice")
                        .child(icon(if testing { Glyph::Stop } else { Glyph::Play }, SM, pal().text))
                        .child(if testing {
                            t("Test stoppen", "Stop test")
                        } else if self.monitor {
                            t("Mithören läuft", "Monitor is on")
                        } else {
                            t("Stimme testen", "Test voice")
                        })
                        .on_click(cx.listener(|s, _, _, cx| {
                            if s.test_monitor {
                                s.stop_test();
                            } else if !s.monitor && !s.live() {
                                s.monitor = true;
                                s.start(false, cx);
                                s.test_monitor = s.monitor;
                            }
                            cx.notify();
                        }))).into_any_element(),
                setting(t("Pegel", "Level"), t("Bewegt sich, wenn du sprichst.", "Moves when you speak."),
                    row().w(px(SETTINGS_CONTROL)).flex_none().child(meter(self.meter))).into_any_element(),
                setting(t("Lautstärke", "Volume"), "",
                    self.slider(Gain::Mic, cx).w(px(SETTINGS_CONTROL)).flex_none()).into_any_element(),
            ]),
        ]
    }

    fn guide_discord(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let direct = self.settings.direct;
        let mut ways: Vec<AnyElement> = self.devices.routes.iter().enumerate().map(|(i, r)| {
            let route = r.clone();
            choice_row(("guide-cable", i), Glyph::Cable, r.name(),
                if i == 0 { t("Am einfachsten", "Easiest") } else { &r.label },
                !direct && self.settings.route.as_ref() == Some(&r.pair()))
                .on_click(cx.listener(move |s, _, _, cx| s.choose_way(Way::Route(route.clone()), cx)))
                .into_any_element()
        }).collect();
        ways.push(choice_row("guide-direct", Glyph::Mic, t("Wie Mikrofon", "Same as mic"),
            match &self.report {
                Some(report) if report.apo => t("Equalizer APO installiert", "Equalizer APO installed"),
                _ => t("Braucht Equalizer APO", "Needs Equalizer APO"),
            }, direct)
            .on_click(cx.listener(|s, _, _, cx| s.choose_way(Way::Direct(None), cx)))
            .into_any_element());
        if self.devices.routes.is_empty() {
            ways.push(setting(t("Virtuelles Kabel", "Virtual cable"),
                t("Nicht installiert. Der einfachste Weg.", "Not installed. The easiest way."),
                self.cable_download(cx)).into_any_element());
        }
        vec![
            section(t("Dein Weg", "Your way"), "", ways),
            section(t("So geht es weiter", "What to do next"),
                t("Fono prüft das hier laufend selbst.", "Fono keeps checking this by itself."), self.route_steps(cx)),
        ]
    }

    fn guide_ready(&self) -> Vec<Div> {
        let mark = |glyph| icon(glyph, MD, pal().accent).mt(px(1.));
        vec![section(t("Gut zu wissen", "Good to know"), "", vec![
            note(mark(Glyph::Plus), t("Sounds hinzufügen", "Add sounds"),
                t("Zieh Dateien ins Fenster oder such im Marktplatz.", "Drag files into the window or search the Market.")).into_any_element(),
            note(mark(Glyph::App), t("Fono läuft im Hintergrund weiter", "Fono keeps running in the background"),
                t("X schließt nur das Fenster. Beenden geht per Rechtsklick auf das Symbol neben der Uhr.",
                  "X only closes the window. Right-click the icon next to the clock to quit.")).into_any_element(),
            note(mark(Glyph::Help), t("Etwas klappt nicht?", "Something not working?"),
                t("Die Hilfe findest du oben rechts unter dem Fragezeichen.", "Help is behind the question mark at the top right.")).into_any_element(),
        ])]
    }

    /// The steps for the chosen way, with a tick for what is done.
    pub(super) fn route_steps(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut steps = vec![];
        // `done` is None while Fono has not looked yet.
        let mut add = |done: Option<bool>, heading: String, text: &'static str, film: Option<Film>, control: Option<AnyElement>, cx: &mut Context<Self>| {
            let mark = if done == Some(true) {
                center().size(px(KEY)).flex_none().rounded(px(RAD_SM)).bg(rgb(pal().accent))
                    .child(icon(Glyph::Check, SM, pal().ink))
            } else {
                number(steps.len() + 1)
            };
            let line = row().flex_none().gap(px(SM)).pr(px(XS))
                .child(note(mark, heading, text).flex_1().min_w_0())
                .when_some(film, |r, film| r.child(self.film_button(film, cx)))
                .map(|r| match (control, done) {
                    (Some(control), _) => r.child(control),
                    (None, Some(true)) => r.child(label(t("Erledigt", "Done")).flex_none()),
                    (None, Some(false)) => r.child(label(t("Offen", "To do")).flex_none()),
                    (None, None) => r,
                });
            let showing = self.film.as_ref().filter(|f| Some(f.film) == film);
            steps.push(match showing {
                Some(showing) => col().flex_none().child(line).child(
                    div().p(px(XS)).child({
                        let screen = div().w_full().rounded(px(RAD_SM)).overflow_hidden().bg(rgb(pal().base))
                            .aspect_ratio(showing.shape);
                        match &showing.picture {
                            Some(picture) => screen.child(img(picture.clone()).size_full()),
                            None => screen,
                        }
                    })).into_any_element(),
                None => line.into_any_element(),
            });
        };
        let report = self.report.as_ref();
        let live = self.live() && !self.engine.as_ref().is_some_and(Engine::connecting);
        if self.settings.direct {
            let apo = report.map(|r| r.apo);
            add(apo, "Equalizer APO".into(), if apo == Some(true) {
                t("Ist installiert.", "Is installed.")
            } else {
                t("Version 1.4.2 schaltet den Schutz der Windows-Audiodienste (Protected AudioDG) systemweit aus, bis du sie deinstallierst. Das kann geschützte Medien betreffen. Sichere vorhandene Filter.",
                  "Version 1.4.2 turns off the protection of Windows audio (Protected AudioDG) system-wide until you uninstall it. This may affect protected media. Back up existing filters.")
            }, (apo != Some(true)).then_some(Film::Apo), (apo == Some(false)).then(|| self.apo_download(cx).into_any_element()), cx);
            let ready = report.map(|r| r.mic && r.effect == Effect::Ready);
            let old = report.is_some_and(|r| r.mic && r.effect == Effect::Old);
            add(ready, t("Mikrofon einrichten", "Set up your mic").into(), if ready == Some(true) {
                t("Dein Mikrofon ist eingerichtet und der Effekt aktuell.", "Your mic is set up and the effect is up to date.")
            } else if old {
                t("Eingerichtet, aber der Effekt ist älter. Discord hört noch nicht alle Stimmeffekte.",
                  "Set up, but the effect is older. Discord does not hear every voice effect yet.")
            } else {
                t("Bestätige die Windows-Abfrage. Wähle im Device Selector unter „Aufnahmegeräte“ nur dein Mikrofon.",
                  "Confirm the Windows prompt. In the Device Selector, choose only your mic under Capture devices.")
            }, (ready != Some(true) && !old).then_some(Film::Mic), (apo == Some(true) && ready == Some(false)).then(|| {
                action("setup-mic")
                    .child(if self.setting_up {
                        t("Warte …", "Wait …")
                    } else if old {
                        t("Aktualisieren", "Update")
                    } else {
                        t("Einrichten", "Set up")
                    })
                    .on_click(cx.listener(|s, _, _, cx| s.setup_direct(cx)))
                    .into_any_element()
            }), cx);
            add(report.map(|r| r.discord), t("In Discord dasselbe Mikrofon wählen", "Choose the same mic in Discord").into(),
                if report.is_some_and(|r| r.discord) {
                    t("Discord nutzt es gerade. „Systemeingabeverarbeitung umgehen“ muss dort aus sein.",
                      "Discord is using it. Bypass System Audio Input Processing must be off there.")
                } else {
                    t("Unter „Sprache & Video“. Schalte dort „Systemeingabeverarbeitung umgehen“ aus. Fono erkennt es, sobald der Mikrofontest oder ein Anruf läuft.",
                      "Under Voice & Video. Turn off Bypass System Audio Input Processing there. Fono notices once the mic test or a call is running.")
                }, None, None, cx);
            add(Some(live), t("Mix starten", "Start the mix").into(), if live {
                t("Der Mix läuft und der Mikrofoneffekt antwortet.", "The mix is running and the microphone effect responds.")
            } else {
                t("Klick im Mischpult auf „Mix starten“.", "Click Start mix on the desk.")
            }, (!live).then_some(Film::Mix), None, cx);
        } else {
            let route = self.devices.route(&self.settings).filter(|_| self.cable_chosen());
            let name = route.map_or("CABLE Output", Route::name);
            add(Some(route.is_some()), t("Virtuelles Kabel", "Virtual cable").into(), if route.is_some() {
                t("Ist installiert, beide Enden sind aktiv.", "Is installed, both ends are active.")
            } else {
                t("Nicht gefunden. Beide Enden müssen in Windows aktiv sein.", "Not found. Both ends must be active in Windows.")
            }, None, route.is_none().then(|| self.cable_download(cx).into_any_element()), cx);
            add(report.map(|r| r.discord), if crate::lang::english() {
                format!("In Discord, choose “{name}” as input device")
            } else {
                format!("In Discord „{name}“ als Eingabegerät wählen")
            }, if report.is_some_and(|r| r.discord) {
                t("Discord nutzt es gerade.", "Discord is using it.")
            } else {
                t("Unter „Sprache & Video“. Fono erkennt es, sobald der Mikrofontest oder ein Anruf läuft.",
                  "Under Voice & Video. Fono notices once the mic test or a call is running.")
            }, None, None, cx);
            add(Some(live), t("Mix starten", "Start the mix").into(), if live {
                t("Der Mix läuft.", "The mix is running.")
            } else if self.settings.auto_discord {
                t("Das macht die Discord-Automatik, sobald Discord das Kabel nutzt.", "Discord auto does this once Discord uses the cable.")
            } else {
                t("Klick im Mischpult auf „Mix starten“.", "Click Start mix on the desk.")
            }, (!live).then_some(Film::Mix), None, cx);
        }
        steps.push(setting(t("Zum Schluss", "Finally"),
            t("Im Mikrofontest von Discord erst sprechen, dann einen Sound abspielen.", "In Discord’s mic test, speak first, then play a sound."),
            self.check_button(cx)).into_any_element());
        steps
    }

    fn film_button(&self, film: Film, cx: &mut Context<Self>) -> Stateful<Div> {
        let playing = self.film.as_ref().is_some_and(|f| f.film == film);
        button(("film", film as usize))
            .child(icon(if playing { Glyph::Stop } else { Glyph::Play }, SM, pal().light))
            .child(if playing { t("Schließen", "Close") } else { "Video" })
            .on_click(cx.listener(move |s, _, _, cx| s.toggle_film(film, cx)))
    }

    pub(super) fn check_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        action("check-setup")
            .child(if self.checking {
                loading_spinner().into_any_element()
            } else {
                icon(Glyph::Reload, TITLE, pal().accent).into_any_element()
            })
            .child(t("Jetzt prüfen", "Check now"))
            .on_click(cx.listener(|s, _, _, cx| s.check_setup(cx)))
    }

    pub(super) fn apo_download(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        action("apo").child(t("Herunterladen ↗", "Download ↗"))
            .on_click(cx.listener(|_, _, _, cx| {
                cx.open_url("https://sourceforge.net/projects/equalizerapo/files/1.4.2/");
            }))
    }
}
