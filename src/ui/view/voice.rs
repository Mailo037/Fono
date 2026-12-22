//! The Voice tab: presets and every effect with a word on what it does.
use super::{settings::{section, setting}, *};

type Flip = fn(&mut crate::routing::Voice);

impl Studio {
    pub(super) fn voice_view(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let v = self.settings.voice;
        let preset = |id: &'static str, glyph, name: &'static str, on: bool| {
            button(id)
                .flex_1()
                .min_w(px(PRESET))
                .h(px(LG + SM))
                .bg(rgb(if on { pal().active } else { pal().field }))
                .when(on, |b| b.text_color(rgb(pal().text)))
                .child(icon(glyph, MD, if on { pal().accent } else { pal().light }))
                .child(div().truncate().child(name))
        };
        let voices = [
            ("tab-natural", Glyph::Natural, t("Natürlich", "Natural"), Preset::Natural),
            ("tab-deep", Glyph::Deep, t("Tief", "Deep"), Preset::Deep),
            ("tab-high", Glyph::High, t("Hoch", "High"), Preset::High),
            ("tab-robot", Glyph::Robot, t("Roboter", "Robot"), Preset::Robot),
            ("tab-radio", Glyph::Radio, t("Funk", "Radio"), Preset::Radio),
            ("tab-monster", Glyph::Monster, "Monster", Preset::Monster),
        ];
        let presets = row()
            .flex_none()
            .flex_wrap()
            .gap(px(XXS))
            .children(voices.map(|(id, glyph, name, voice)| preset(id, glyph, name, {
                    // Chosen as long as choosing it again would change nothing.
                    let mut same = v;
                    voice.apply(&mut same);
                    same == v
                })
                .on_click(cx.listener(move |s, _, _, cx| s.voice_preset(voice, cx)))))
            // Back to the voice before the first preset.
            .when(self.voice_before_preset.is_some(), |r| r.child(square("tab-reset")
                .tooltip(tip(t("Zurück zur Stimme davor", "Back to the voice before")))
                .size(px(LG + SM))
                .bg(rgb(pal().field))
                .child(icon(Glyph::Reload, MD, pal().light))
                .on_click(cx.listener(|s, _, _, cx| s.reset_voice_preset(cx)))));
        let own = self.own_voices(cx);
        // Right-click resets a level, like on the knobs.
        let level = |name: &'static str, hint: &'static str, gain: Gain, cx: &mut Context<Self>| {
            setting(name, hint, row().flex_none().gap(px(SM))
                .child(self.slider(gain, cx).w(px(VOICE_CONTROL)).flex_none())
                .child(div().w(px(SWITCH))))
                .on_mouse_down(MouseButton::Right, cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    s.open_popup(e.position, Target::Level(gain), cx);
                }))
                .into_any_element()
        };
        let effect = |id: &'static str, name: &'static str, hint: &'static str, gain: Option<Gain>, on: bool,
                      flip: Flip, cx: &mut Context<Self>| {
            setting(name, hint, row().flex_none().gap(px(SM))
                .when_some(gain, |r, gain| {
                    r.child(self.slider(gain, cx).w(px(VOICE_CONTROL)).flex_none().when(!on, |s| s.opacity(0.5)))
                })
                .child(toggle(id, on).on_click(cx.listener(move |s, _, _, cx| s.toggle_effect(flip, cx)))))
                .on_mouse_down(MouseButton::Right, cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    s.open_popup(e.position, Target::Knob { gain, on, flip }, cx);
                }))
                .into_any_element()
        };
        let monitor = self.monitor || self.waiting.monitor;
        col()
            .id("voice")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .items_center()
            .child(
                col()
                    .flex_none()
                    .w_full()
                    .max_w(px(SETTINGS_WIDTH))
                    .gap(px(MD))
                    .child(col().flex_none().gap(px(XXS)).child(presets).child(own))
                    .children(self.own_switch(Group::Voice, cx))
                    .child(section(t("Klang", "Tone"), "", vec![
                        level(t("Lautstärke", "Volume"), t("Wie laut andere dich hören.", "How loud others hear you."), Gain::Mic, cx),
                        level("Pitch", t("Macht deine Stimme tiefer oder höher.", "Makes your voice deeper or higher."), Gain::Pitch, cx),
                        level("Bass", t("Wärme und Druck.", "Warmth and weight."), Gain::Bass, cx),
                        level(t("Mitten", "Mid"), t("Wie nah und deutlich du klingst.", "How close and clear you sound."), Gain::Mid, cx),
                        level(t("Höhen", "Treble"), t("Glanz oder Dumpfheit.", "Bright or muffled."), Gain::Treble, cx),
                    ]))
                    .child(section(t("Effekte", "Effects"), "", vec![
                        effect("tab-distortion", t("Verzerrung", "Distortion"), t("Rau und übersteuert.", "Rough and overdriven."),
                            Some(Gain::Distortion), v.distortion, |v| v.distortion = !v.distortion, cx),
                        effect("tab-radio-fx", t("Funkgerät", "Radio"), t("Schmal wie durch ein Walkie-Talkie.", "Narrow like a walkie-talkie."),
                            Some(Gain::Radio), v.radio, |v| v.radio = !v.radio, cx),
                        effect("tab-metal", t("Metallisch", "Metallic"), t("Schwingend wie ein Roboter.", "Buzzing like a robot."),
                            Some(Gain::Metal), v.metal, |v| v.metal = !v.metal, cx),
                        effect("tab-reverb", t("Hall", "Reverb"), t("Wie in einem großen Raum.", "Like in a large room."),
                            Some(Gain::Echo), v.echo, |v| v.echo = !v.echo, cx),
                        level("Echo", t("Abstand der Wiederholungen beim Hall.", "Time between the repeats of the reverb."),
                            Gain::EchoDuration, cx),
                    ]))
                    .child(section(t("Sauberer Ton", "Clean-up"), "", vec![
                        effect("tab-denoise", t("Rauschen", "Noise"), t("Dämpft Lüfter und Tippen.", "Dampens fans and typing."),
                            Some(Gain::Denoise), v.denoise, |v| v.denoise = !v.denoise, cx),
                        effect("tab-gate", "Gate", t("Schließt, wenn du nicht sprichst.", "Closes while you are not talking."),
                            Some(Gain::Gate), v.gate, |v| v.gate = !v.gate, cx),
                        effect("tab-comp", t("Kompressor", "Compressor"), t("Gleicht Leises und Lautes an.", "Evens out quiet and loud parts."),
                            Some(Gain::Compress), v.compress, |v| v.compress = !v.compress, cx),
                        effect("tab-hum", t("Brummfilter", "Hum filter"), t("Senkt tiefes Brummen.", "Reduces low hum."),
                            None, v.highpass, |v| v.highpass = !v.highpass, cx),
                    ]))
                    .child(section(t("Anhören", "Listen"), "", vec![
                        setting(t("Eigene Stimme hören", "Hear your own voice"), t("Nur du hörst das.", "Only you hear this."),
                            toggle("tab-monitor", monitor).on_click(cx.listener(|s, _, _, cx| {
                                s.set_monitor(!s.monitor && !s.waiting.monitor, cx);
                                cx.notify();
                            }))).into_any_element(),
                    ])),
            )
    }

    /// Voices the user has saved. They are the same in every profile.
    fn own_voices(&self, cx: &mut Context<Self>) -> Div {
        let voices = self.settings.voices.iter().enumerate().map(|(i, saved)| {
            let on = saved.voice == self.settings.voice;
            button(("own-voice", i))
                .h(px(LG + SM))
                .pr(px(SMALL))
                .bg(rgb(if on { pal().active } else { pal().field }))
                .when(on, |b| b.text_color(rgb(pal().text)))
                .child(profile_icon(&saved.icon, MD, if on { pal().accent } else { pal().light }))
                .child(div().max_w(px(PROFILE_WIDTH)).truncate().child(saved.name.clone()))
                .child(center().id(("own-voice-menu", i)).tooltip(tip(t("Ändern oder löschen", "Change or delete"))).size(px(LG)).flex_none().rounded(px(RAD_SM))
                    .hover(|v| v.bg(rgb(pal().track)))
                    .child(icon(Glyph::Down, SM, pal().soft))
                    .on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        s.finish_naming(true);
                        s.open_popup(e.position(), Target::Voice(i), cx);
                    })))
                .on_mouse_down(MouseButton::Right, cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    s.finish_naming(true);
                    s.open_popup(e.position, Target::Voice(i), cx);
                }))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.finish_naming(true);
                    s.use_voice(i, cx);
                }))
        }).collect::<Vec<_>>();
        let edited = self.naming.as_ref().and_then(|(what, _)| match what {
            Named::Voice(i) => self.settings.voices.get(*i).map(|saved| (*what, saved)),
            _ => None,
        });
        let dropped = match self.dropping {
            Some(Named::Voice(i)) => self.settings.voices.get(i).map(|saved| (i, saved)),
            _ => None,
        };
        col()
            .flex_none()
            .gap(px(XXS))
            .child(row().flex_wrap().gap(px(XXS)).children(voices)
                .when(self.settings.voices.len() < MAX_VOICES, |r| r.child(
                    button("save-voice").tooltip(tip(t("Jetzigen Klang für alle Profile speichern", "Keep the current sound for all profiles"))).h(px(LG + SM)).bg(rgb(pal().field))
                        .child(icon(Glyph::Plus, MD, pal().light))
                        .child(t("Stimme speichern", "Save voice"))
                        .on_click(cx.listener(|s, _, _, cx| s.add_voice(cx))))))
            .when_some(edited, |c, (what, saved)| c.child(
                col().p(px(SMALL)).rounded(px(RAD)).bg(rgb(pal().tile))
                    .child(self.name_editor(what, &saved.name, &saved.icon, cx))))
            .when_some(dropped, |c, (i, saved)| c.child(
                row().p(px(SMALL)).pl(px(SM)).gap(px(SMALL)).rounded(px(RAD)).bg(rgb(pal().tile))
                    .child(div().flex_1().min_w_0().truncate().child(if crate::lang::english() {
                        format!("Delete “{}” from all profiles?", saved.name)
                    } else {
                        format!("„{}“ aus allen Profilen löschen?", saved.name)
                    }))
                    .child(button("voice-keep").child(t("Behalten", "Keep"))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.dropping = None;
                            cx.notify();
                        })))
                    .child(button("voice-drop").tooltip(tip_with(t("Bestätigen", "Confirm"), t("Eingabe", "Enter"))).text_color(rgb(pal().danger)).bg(rgb(pal().base))
                        .child(t("Löschen", "Delete"))
                        .on_click(cx.listener(move |s, _, _, cx| s.delete_voice(i, cx))))))
    }
}
