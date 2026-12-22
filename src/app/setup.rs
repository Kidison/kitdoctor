use super::*;

impl Session {
    fn pick_yarg(&mut self) {
        if self.playback.is_some() {
            self.notify("Exit the demo before loading your YARG bindings.", true);
            return;
        }
        let mut dialog = rfd::FileDialog::new()
            .set_title("Choose bindings.json from YARG's profiles folder")
            .add_filter("YARG bindings", &["json", "bak"]);
        if let Some(dir) = yarg::profiles_dir() {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.pick_file() {
            self.load_yarg(&path);
        }
    }
    pub(super) fn load_yarg(&mut self, path: &std::path::Path) {
        self.yarg_maps.clear();
        match yarg::load(path) {
            Ok(maps) => {
                self.notice = None;
                self.yarg_maps = maps;
            }
            Err(e) => self.notify(e, true),
        }
    }
    pub(super) fn apply_yarg(&mut self, map: &yarg::DrumMap) {
        map.apply(&mut self.settings);
        self.yarg_maps.clear();
        self.confirm_reset = false;
        let mut text = format!("Loaded {} notes from {}.", map.notes.len(), map.profile);
        if !map.clashes.is_empty() {
            let notes: Vec<_> = map.clashes.iter().map(u8::to_string).collect();
            text += &format!(
                " Check these notes. YARG binds them to more than one lane: {}.",
                notes.join(", ")
            );
        }
        self.notify(text, !map.clashes.is_empty());
    }
    fn yarg_card(&mut self, ui: &mut Ui) {
        let mut picked = None;
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if self.yarg_maps.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    if action(ui, Icon::Open, "Load from YARG…", Kind::Neutral, true).clicked() {
                        self.pick_yarg();
                    }
                    ui.weak("Copy lanes and velocity thresholds from a YARG profile.");
                });
                return;
            }
            section(ui, Icon::Open, "Choose a YARG profile");
            ui.weak("This replaces all lanes and thresholds here. Your labels stay. Notes missing from the profile become Unbound.");
            for (i, map) in self.yarg_maps.iter().enumerate() {
                let text = format!("{} · {} · {} notes", map.profile, map.mode, map.notes.len());
                ui.push_id(i, |ui| {
                    if action(ui, Icon::Drum, &text, Kind::Primary, true).clicked() {
                        picked = Some(i);
                    }
                });
            }
            if ui.button("Cancel").clicked() {
                self.yarg_maps.clear();
            }
        });
        if let Some(i) = picked {
            let map = self.yarg_maps.swap_remove(i);
            self.apply_yarg(&map);
        }
    }
    pub(super) fn bindings_tab(&mut self, ui: &mut Ui) {
        let c = palette(ui);
        let mut notes: Vec<_> = self.settings.notes.keys().copied().collect();
        notes.sort_by_key(|&n| (drummap::info(n).pad, n));
        if notes.is_empty() {
            self.empty(ui,Icon::Bind,"Map your drum pads","Connect your kit and hit each pad and rim, or open a recording. Each MIDI note will appear here.");
            self.yarg_card(ui);
            return;
        }
        card(ui).show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui|{
                section(ui,Icon::Bind,"Game lanes");
                tag(ui,if self.settings.bindings_confirmed{"Confirmed"}else{"Review needed"},if self.settings.bindings_confirmed{c.good}else{c.amber});
            });
            ui.weak("Match each note to its lane in your game. Choose Unbound for unused zones. These changes only affect KitDoctor.");
            ui.horizontal_wrapped(|ui|{
                ui.add(TextEdit::singleline(&mut self.binding_filter).hint_text("Find a pad or MIDI note").desired_width(185.));
                if !self.binding_filter.is_empty()&&ui.small_button("Clear").clicked(){self.binding_filter.clear();}
                check(ui,&mut self.settings.bindings_confirmed,"These lanes match my game");
                if self.analysis.is_some()&&ui.link("View results").clicked(){self.tab=Tab::Results;}
            });
        });
        self.yarg_card(ui);
        let filter = self.binding_filter.trim().to_lowercase();
        notes.retain(|&n| {
            self.settings.label_of(n).to_lowercase().contains(&filter)
                || drummap::info(n).name.to_lowercase().contains(&filter)
        });
        let global = self.settings.game_vel_threshold;
        let mut remove = None;
        card(ui).inner_margin(14).show(ui,|ui|{
            ui.set_width(ui.available_width());
            let wide=ui.available_width()>815.;
            if notes.is_empty(){ui.weak("No matching notes. Try a different name or number.");return;}
            ScrollArea::horizontal().id_salt("note_table").show(ui,|ui|{
                Grid::new("notes").min_col_width(22.).spacing([if wide{15.}else{8.},9.]).show(ui,|ui|{
                    for header in ["Note","Pad / zone","Game lane","Your label","Threshold"]{small(ui,header);}
                    if wide{small(ui,"Hits");small(ui,"Median");}
                    ui.end_row();
                    for n in notes{
                        let ns=self.settings.notes.get_mut(&n).unwrap();
                        let (count,median)=self.analysis.as_ref().and_then(|a|a.stats.iter().find(|s|s.note==n)).map_or((0,0),|s|(s.count,s.median));
                        ui.monospace(n.to_string());
                        ui.label(drummap::info(n).name).on_hover_text(format!("{count} recorded hits · Median velocity {median}"));
                        let previous=ns.lane;
                        combo(("lane",n),if wide{165.}else{146.}).selected_text(match ns.lane{
                            Some(l)=>RichText::new(l.name()).color(c.lane(l.color())),
                            None=>RichText::new("Unbound").color(c.sub),
                        }).show_ui(ui,|ui|{
                            ui.selectable_value(&mut ns.lane,None,"Unbound");
                            for l in Lane::ALL{ui.selectable_value(&mut ns.lane,Some(l),RichText::new(l.name()).color(c.lane(l.color())));}
                        });
                        if ns.lane!=previous{self.settings.bindings_confirmed=false;}
                        ui.add_sized([if wide{154.}else{108.},32.],TextEdit::singleline(&mut ns.label).id_salt(("label",n)).hint_text("Label"));
                        ui.horizontal(|ui|{
                            let mut own=ns.vel_threshold.is_some();
                            if check(ui,&mut own,"").on_hover_text("Use a separate velocity threshold for this note").changed(){ns.vel_threshold=own.then_some(global);}
                            if let Some(v)=&mut ns.vel_threshold{ui.add(DragValue::new(v).range(0..=127));}
                            else{small(ui,format!("Auto ({global})"));}
                        });
                        if wide{ui.label(count.to_string());ui.label(if count==0{"—".into()}else{median.to_string()});}
                        if count==0&&ui.small_button("×").on_hover_text("Forget this note").clicked(){remove=Some(n);}
                        ui.end_row();
                    }
                });
            });
            rule(ui);
            ui.weak("Check a threshold to override the game setting for that note. Auto uses the value in Settings.");
            if self.confirm_reset{
                ui.horizontal_wrapped(|ui|{
                    ui.label("Replace all lanes with standard guesses?");
                    if action(ui,Icon::Reset,"Reset lanes",Kind::Danger,true).clicked(){
                        for (n,ns) in &mut self.settings.notes{ns.lane=drummap::info(*n).default_lane;}
                        self.settings.bindings_confirmed=false;
                        self.confirm_reset=false;
                    }
                    if ui.button("Cancel").clicked(){self.confirm_reset=false;}
                });
            }else if ui.button("Reset lanes to defaults…").clicked(){self.confirm_reset=true;}
        });
        if let Some(n) = remove {
            self.settings.notes.remove(&n);
            self.monitor.notes.remove(&n);
        }
    }
    pub(super) fn settings_tab(&mut self, ui: &mut Ui) {
        let demo = self.playback.is_some();
        let s = &mut self.settings;
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, Icon::Drum, "Kit and game");
            setting(
                ui,
                "Drum module",
                "Use your brand’s terminology in suggested fixes.",
                |ui| {
                    combo("brand", 249.)
                        .selected_text(s.brand.name())
                        .show_ui(ui, |ui| {
                            for brand in Brand::ALL {
                                ui.selectable_value(&mut s.brand, brand, brand.name());
                            }
                        });
                },
            );
            rule(ui);
            setting(
                ui,
                "Game velocity threshold",
                "Match your in-game setting. Set to 0 to turn this check off.",
                |ui| {
                    ui.add(Slider::new(&mut s.game_vel_threshold, 0..=127));
                },
            );
        });
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                section(ui, Icon::Tune, "Trigger detection");
                if ui
                    .button("Restore defaults")
                    .on_hover_text("Reset the four detection controls below")
                    .clicked()
                {
                    let d = Settings::default();
                    s.retrigger_ms = d.retrigger_ms;
                    s.zone_double_ms = d.zone_double_ms;
                    s.crosstalk_ms = d.crosstalk_ms;
                    s.crosstalk_ratio = d.crosstalk_ratio;
                }
            });
            for (name, desc, value, min, max) in [
                (
                    "Double trigger window",
                    "Two strikes on the same note.",
                    &mut s.retrigger_ms,
                    10.,
                    80.,
                ),
                (
                    "Zone double window",
                    "Two zones on one pad firing together.",
                    &mut s.zone_double_ms,
                    2.,
                    40.,
                ),
                (
                    "Crosstalk window",
                    "A second pad firing after a strong hit.",
                    &mut s.crosstalk_ms,
                    5.,
                    60.,
                ),
            ] {
                setting(ui, name, desc, |ui| {
                    ui.add(Slider::new(value, min..=max).integer().suffix(" ms"));
                });
            }
            setting(
                ui,
                "Crosstalk strength",
                "Maximum velocity relative to the stronger hit.",
                |ui| {
                    let mut pct = s.crosstalk_ratio * 100.;
                    if ui
                        .add(Slider::new(&mut pct, 10.0..=80.0).integer().suffix("%"))
                        .changed()
                    {
                        s.crosstalk_ratio = pct / 100.;
                    }
                },
            );
        });
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, Icon::Sun, "Appearance");
            ui.horizontal_wrapped(|ui| {
                segment(
                    ui,
                    &mut s.dark_mode,
                    [(Icon::Sun, "Light"), (Icon::Moon, "Dark")],
                    193.,
                );
                check(ui, &mut s.reduce_motion, "Reduce motion");
            });
        });
        small(
            ui,
            if demo {
                "Demo kit settings are temporary. Appearance preferences are saved.".into()
            } else {
                format!("Changes save automatically to {}", config_path().display())
            },
        );
    }
    pub(super) fn help_tab(&mut self, ui: &mut Ui) {
        card(ui).show(ui,|ui|{
            ui.set_width(ui.available_width());
            section(ui,Icon::Help,"Your first kit check");
            for (num,title,body,tab) in [
                ("1","Connect your module","Select your MIDI input, then Connect. Hit every head, rim, bell and edge. Try the hi-hat open and closed.",Tab::Live),
                ("2","Check your lanes","Match the notes to your in-game lanes. Confirm them once every zone looks right.",Tab::Bindings),
                ("3","Match your game settings","Choose the module brand and set the velocity threshold used by the game.",Tab::Settings),
                ("4","Record a short test","Record soft and strong hits, a steady groove and a few fills. Press Stop to see suggested fixes. Change one thing at a time and retest.",Tab::Live),
            ]{
                rule(ui);
                ui.horizontal(|ui|{
                    ui.label(RichText::new(format!("{num}.  {title}")).font(bold(15.)));
                    if ui.link(tab.label().0).clicked(){self.tab=tab;}
                });
                ui.weak(body);
            }
        });
        card(ui).show(ui,|ui|{
            ui.set_width(ui.available_width());
            section(ui,Icon::Info,"Common questions");
            for (q,a) in [
                ("Why is my module missing?","Connect and power on the kit, then refresh the input list. Close any other program using the device and try again."),
                ("How do I record while playing?","If the game and KitDoctor can both open the module, use it directly. Otherwise use a virtual MIDI port such as loopMIDI on Windows, IAC Driver on Mac, or a virtual ALSA port on Linux. Choose the module for input and the virtual port for MIDI thru, then Connect. Select that virtual port in the game and rebind the notes."),
                ("How do I compare a song?","Record the song, then open Song check and choose the matching drum chart. Match the game, difficulty, speed and drum mode. Edit range lets you trim menu taps and loose hits without changing the recording."),
                ("How do I read the timing?","Early and Late set the allowed milliseconds on either side of an aligned note. Hover over a stroke in Timeline to see its timing. Auto-alignment absorbs steady delay, so results can differ from your game."),
                ("What counts as a possible mistake?","A nearby wrong lane, a stroke just outside the timing window or a clean extra hit. Check the bindings first. Missing MIDI can mean either a missed stroke or a failed trigger."),
                ("Can I use Stage Tour or another game?","Yes, if your computer sees your drums as a MIDI input. Four pads and a kick usually work with Pro drums off. Song check needs a matching .chart or drum MIDI file. KitDoctor cannot read a game’s song library."),
                ("What should I adjust first?","Check each zone’s binding. For doubles, try more retrigger cancellation. For crosstalk, check rack vibration and increase cancellation on the receiving pad. For missing light hits, compare your game threshold with your softest strikes."),
                ("How do I share a report?","In Results choose Export. Copy a report to paste into a chat or save a text file. You can omit raw hits from either. The CSV always includes individual hits."),
            ]{CollapsingHeader::new(RichText::new(q).font(bold(15.))).show(ui,|ui|{ui.label(a);});}
        });
        small(
            ui,
            format!(
                "KitDoctor {}  ·  © KitDoctor contributors  ·  GPLv3  ·  No warranty",
                env!("CARGO_PKG_VERSION")
            ),
        );
        small(ui, "Recordings stay on your computer. See LICENSE for redistribution terms and kitdoctor.gitlab.io/#source for the code.");
    }
}
fn setting(ui: &mut Ui, name: &str, desc: &str, control: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let w = ui.available_width() - 273.;
        ui.allocate_ui_with_layout(vec2(w, 43.), Layout::top_down(Align::Min), |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 2.;
            ui.label(RichText::new(name).font(bold(15.)));
            ui.label(RichText::new(desc).size(13.5).weak());
        });
        ui.spacing_mut().slider_width = 163.;
        control(ui);
    });
}
