//! O plano guiado do Planejador (canvas "Craft — Planejador para quem é novo", 11/12/2026).
//!
//! É a vista padrão da subaba, para quem chega: três passos sempre à vista (colar o item, dizer o que quer, seguir o
//! plano) e um plano só, no lugar da tabela de receitas. Não tem conta própria: o plano sem risco é o roteiro da
//! receita por vaga ([`gde_core::craft::slots`]) e o "Aceito arriscar para terminar" é o melhor caminho que poupa o
//! item ([`Level::Limited`]). A tela completa, com todas as receitas e os números, fica a um clique.

use gde_core::craft::slots::OutlineStep;
use iced::widget::column;

use super::*;

/// Quantos tipos cada assunto mostra no passo 2; o resto fica para a busca.
const SUBJECT_MAX: usize = 8;
/// A largura da coluna dos rótulos de um passo ("Para quê", "Chance", "Se não vier"), em pixels do desenho.
const LABEL_COL: f32 = 140.0;

/// Os assuntos do passo 2 e as tags do jogo de cada um. O tipo entra no primeiro assunto que tiver uma tag dele: uma
/// resistência a fogo (tags `elemental`, `fire`, `resistance`) é das resistências, não do dano.
const SUBJECTS: [(&str, &[&str]); 7] = [
    ("plan.subject.life", &["life", "mana"]),
    ("plan.subject.resist", &["resistance"]),
    ("plan.subject.attr", &["attribute"]),
    ("plan.subject.defence", &["armour", "evasion", "energy_shield"]),
    ("plan.subject.crit", &["critical", "speed"]),
    ("plan.subject.minion", &["minion", "gem", "aura"]),
    ("plan.subject.damage", &["damage", "attack", "caster", "physical", "elemental", "fire", "cold", "lightning", "chaos"]),
];

/// O assunto de um tipo de modificador (a posição em [`SUBJECTS`]); `None` para o que só a busca acha.
pub(super) fn subject_of(row: &CraftRow) -> Option<usize> {
    SUBJECTS.iter().position(|(_, tags)| row.tags.iter().any(|tag| tags.contains(&tag.as_str())))
}

/// Um lugar do item no plano guiado: o texto e, à direita, o estado ("falta", "marcado como feito").
fn slot_box<'a>(theme: Theme, label: String, tag: String, ink: Color, tag_ink: Color, edge: Color) -> Element<'a, Up> {
    container(
        row![
            text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(ink).width(Length::Fill),
            text(tag).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tag_ink),
        ]
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([theme.px(7.0), theme.px(12.0)]))
    .style(move |_| container::Style {
        background: Some(Background::Color(tk::PANEL_2)),
        border: Border { color: edge, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
        ..Default::default()
    })
    .into()
}

/// Uma linha de um passo: o rótulo em versal ("Para quê") e o texto.
fn fact<'a>(theme: Theme, label: String, content: String, ink: Color) -> Element<'a, Up> {
    row![
        container(eyebrow(theme, label, tk::COPPER))
            .width(Length::Fixed(theme.px(LABEL_COL)))
            .padding(Padding { top: theme.px(3.0), ..Padding::ZERO }),
        text(content).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(ink).width(Length::Fill),
    ]
    .spacing(theme.px(10.0))
    .into()
}

/// Um cartão do plano guiado: o fundo do painel e a borda na cor dada.
fn plate<'a>(theme: Theme, content: impl Into<Element<'a, Up>>, edge: Color) -> container::Container<'a, Up> {
    container(content).padding(Padding::from([theme.px(12.0), theme.px(16.0)])).style(move |_| container::Style {
        background: Some(Background::Color(tk::PANEL)),
        border: Border { color: edge, width: 1.0, radius: Radius::new(tk::RADIUS) },
        ..Default::default()
    })
}

impl Planner {
    /// Há um plano para mostrar: uma conta feita ou rodando.
    fn has_plan(&self) -> bool {
        self.plan.is_some() || self.run.is_some() || !self.results.is_empty()
    }

    /// Em que passo o plano guiado está: o que o estado pede (sem item, colar; com item e sem conta, dizer o que quer;
    /// com conta, o plano) ou um passo anterior que o jogador pediu para rever.
    pub(super) fn stage(&self) -> Stage {
        let auto = if self.pasted.is_none() {
            Stage::Paste
        } else if self.has_plan() {
            Stage::Plan
        } else {
            Stage::Targets
        };
        match self.stage {
            Some(wanted) if wanted <= auto => wanted,
            _ => auto,
        }
    }

    /// O resultado da receita por vaga de onde sai o plano sem risco: o que continua o item colado; sem ele (o item
    /// colado não pode ser mexido), o que recomeça numa base nova.
    fn slots_result(&self) -> Option<&RecipeResult> {
        let slots = || self.results.iter().filter(|r| r.spec.id == RecipeId::Slots);
        slots().find(|r| !r.spec.restart).or_else(|| slots().next())
    }

    /// Os alvos que o jogador marcou como feitos, pelos passos do roteiro que dão um alvo só.
    fn marked_targets(&self) -> Vec<usize> {
        let Some(outline) = self.slots_result().and_then(|r| r.outline.as_ref()).filter(|_| !self.stale) else { return Vec::new() };
        self.done.iter().filter_map(|&i| outline.steps.get(i)).filter(|s| s.targets.len() == 1).map(|s| s.targets[0]).collect()
    }

    /// Os três passos, sempre à vista: o de agora aceso, os que já passaram com o visto e um clique para voltar.
    pub(super) fn stepper<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Up> {
        let now = self.stage();
        let mut pills = Row::new().spacing(theme.px(6.0)).align_y(iced::Alignment::Center);
        for (stage, key) in [(Stage::Paste, "plan.step1"), (Stage::Targets, "plan.step2"), (Stage::Plan, "plan.step3")] {
            let current = stage == now;
            // Só dá para ir a um passo que já tem o que mostrar.
            let open = match stage {
                Stage::Paste => true,
                Stage::Targets => self.pasted.is_some(),
                Stage::Plan => self.has_plan(),
            };
            let ink = if current {
                tk::FORGE_TEXT
            } else if open {
                tk::TEXT_2
            } else {
                tk::MUTED
            };
            let mut face = Row::new().spacing(theme.px(6.0)).align_y(iced::Alignment::Center);
            if stage < now {
                face = face.push(widgets::glyph(theme, Icon::Check, theme.px(12.0), tk::OK));
            }
            face = face.push(text(dict.t(key)).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(ink));
            let message = (open && !current).then_some(Up::Plan(Message::Stage(stage)));
            pills = pills.push(button(face).padding(Padding::from([theme.px(5.0), theme.px(12.0)])).on_press_maybe(message).style(
                move |_, status| button::Style {
                    background: Some(if current {
                        tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM)
                    } else {
                        Background::Color(if Touch::of(status).lit() { tk::PANEL_2 } else { tk::PANEL })
                    }),
                    text_color: ink,
                    border: Border { color: if current { tk::COPPER } else { tk::LINE_2 }, width: 1.0, radius: Radius::new(tk::RADIUS_PILL) },
                    ..Default::default()
                },
            ));
        }
        pills.into()
    }

    /// O corpo do plano guiado, no passo em que ele está.
    pub(super) fn guide<'a>(
        &'a self,
        theme: Theme,
        dict: Dictionary,
        pace: Pace,
        view: GameView<'_>,
        prices: Option<&CraftPrices>,
        unit: Unit,
    ) -> Element<'a, Up> {
        match self.stage() {
            Stage::Paste => self.guide_paste(theme, dict, view),
            Stage::Targets => self.guide_targets(theme, dict, pace, view, prices, unit),
            Stage::Plan => self.guide_plan(theme, dict, view, prices, unit),
        }
    }

    /// A coluna da esquerda do plano guiado: o item, que rola sozinho.
    fn guide_left<'a>(&'a self, theme: Theme, content: Column<'a, Up>) -> Element<'a, Up> {
        scrollable(content.spacing(theme.px(16.0)).padding(Padding { right: theme.px(10.0), ..Padding::ZERO }))
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .width(Length::Fixed(theme.px(LEFT_WIDTH)))
            .height(Length::Fill)
            .into()
    }

    /// A cabeça do painel da direita: o nome do passo.
    fn guide_head<'a>(theme: Theme, label: String) -> Element<'a, Up> {
        row![container(eyebrow(theme, label, tk::NAV_ACTIVE)).width(Length::Fill)].align_y(iced::Alignment::Center).height(Length::Fill).into()
    }

    // ───────────────────────────── passo 1: colar ─────────────────────────────

    /// A primeira vez: os três passos em palavras, o Ctrl+C do jogo, o Colar e o anel de exemplo.
    fn guide_paste<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Up> {
        let step = |label: String, title: String, lines: Vec<Element<'a, Up>>, lit: bool| -> Element<'a, Up> {
            let mut body = Column::new()
                .spacing(theme.px(8.0))
                .push(eyebrow(theme, label, if lit { tk::COPPER_2 } else { tk::MUTED }))
                .push(text(title).font(tk::body_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE));
            for item in lines {
                body = body.push(item);
            }
            container(body)
                .width(Length::FillPortion(1))
                .padding(theme.px(18.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(if lit { tk::PANEL_2 } else { tk::PANEL })),
                    border: Border { color: if lit { tk::COPPER_DIM } else { tk::LINE }, width: 1.0, radius: Radius::new(tk::RADIUS) },
                    ..Default::default()
                })
                .into()
        };
        // As teclas do jogo: nomes de tecla, iguais nos dois idiomas.
        let keys = row![
            widgets::keycap(theme, "Ctrl".to_owned(), Fs::Sm, false),
            note(theme, "+".to_owned(), tk::MUTED),
            widgets::keycap(theme, "C".to_owned(), Fs::Sm, false),
        ]
        .spacing(theme.px(8.0))
        .align_y(iced::Alignment::Center);
        let words = |key: &str, ink: Color| line(theme, dict.t(key), ink);
        let cards = row![
            step(
                dict.t("plan.guide.paste.now"),
                dict.t("plan.guide.paste.s1"),
                vec![words("plan.guide.paste.s1a", tk::TEXT_2), keys.into(), words("plan.guide.paste.s1b", tk::TEXT_2)],
                true,
            ),
            step(
                dict.t("plan.guide.paste.n2"),
                dict.t("plan.guide.paste.s2"),
                vec![words("plan.guide.paste.s2a", tk::TEXT_2), note(theme, dict.t("plan.guide.paste.s2b"), tk::MUTED)],
                false,
            ),
            step(
                dict.t("plan.guide.paste.n3"),
                dict.t("plan.guide.paste.s3"),
                vec![words("plan.guide.paste.s3a", tk::TEXT_2), note(theme, dict.t("plan.guide.paste.s3b"), tk::MUTED)],
                false,
            ),
        ]
        .spacing(theme.px(16.0));
        let actions = row![
            widgets::forge_action_btn(theme, Icon::Copy, dict.t("plan.empty.btn"), Some(Up::Plan(Message::Paste))),
            widgets::accent_link(theme, dict.t("plan.guide.paste.example"), Up::Plan(Message::PasteExample)),
        ]
        .spacing(theme.px(20.0))
        .align_y(iced::Alignment::Center);
        let mut page = Column::new()
            .spacing(theme.px(22.0))
            .align_x(iced::Alignment::Center)
            .push(
                column![
                    text(dict.t("plan.guide.paste.title")).font(tk::title_font()).size(theme.fs(Fs::X2l)).color(tk::TITLE),
                    container(
                        text(dict.t("plan.guide.paste.sub"))
                            .font(tk::body_font())
                            .size(theme.fs(Fs::Md))
                            .color(tk::TEXT_2)
                            .align_x(iced::alignment::Horizontal::Center)
                    )
                    .max_width(theme.px(760.0)),
                ]
                .spacing(theme.px(10.0))
                .align_x(iced::Alignment::Center),
            )
            .push(cards)
            .push(actions);
        if let Some((key, class)) = &self.paste_error {
            let class = view.game_name(class, Some(NameKind::Classes));
            page = page.push(note(theme, dict.tp(key, &[("class", &class)]), tk::WARN));
        }
        let small = |key: &str| -> Element<'a, Up> {
            text(dict.t(key)).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::TEXT_2).width(Length::FillPortion(1)).into()
        };
        page = page
            .push(widgets::hairline(tk::LINE))
            .push(row![small("plan.guide.paste.what"), small("plan.guide.paste.tip"), small("plan.guide.paste.reads")].spacing(theme.px(28.0)));
        let page = container(page).max_width(theme.px(1080.0));
        scrollable(container(page).width(Length::Fill).center_x(Length::Fill).padding(Padding::from([theme.px(28.0), theme.px(16.0)])))
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .height(Length::Fill)
            .into()
    }

    // ───────────────────────────── o item, com os lugares ─────────────────────────────

    /// "Seu item": a base e os lugares de prefixo e de sufixo — o que o item tem (um clique pede como alvo), o que você
    /// pediu e ainda falta, e o que está livre. Com `check`, também a checagem do que foi pedido.
    fn slots_card<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, check: bool) -> Element<'a, Up> {
        let Some(pasted) = &self.pasted else { return Space::new().into() };
        let lang = mod_lang(view);
        let item = &pasted.item;
        let facts = dict.tp("plan.startLine", &[("rarity", &rarity_word(dict, item.rarity)), ("ilvl", &item.ilvl.to_string())]);
        let mut head = Row::new().spacing(theme.px(12.0)).align_y(iced::Alignment::Center);
        if let Some(handle) = crate::game_icons::by_path(&item.base.img) {
            head = head.push(
                container(iced::widget::image(handle).content_fit(iced::ContentFit::ScaleDown))
                    .max_width(theme.px(48.0))
                    .max_height(theme.px(64.0)),
            );
        }
        let name = column![
            eyebrow(theme, dict.t("plan.guide.item"), tk::COPPER),
            text(base_name(view, &item.base.name, &item.base.pt)).font(tk::body_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE),
            note(theme, facts, tk::MUTED),
        ]
        .spacing(theme.px(1.0))
        .width(Length::Fill);
        let paste = widgets::hint(
            theme,
            widgets::small_action_btn(theme, Icon::Copy, dict.t("plan.paste"), Up::Plan(Message::Paste)),
            dict.t("plan.pasteTip"),
            iced::widget::tooltip::Position::Top,
        );
        let mut body = Column::new().push(head.push(name).push(paste));
        if let Some((key, class)) = &self.paste_error {
            let class = view.game_name(class, Some(NameKind::Classes));
            body = body.push(container(note(theme, dict.tp(key, &[("class", &class)]), tk::WARN)).padding(Padding { top: theme.px(8.0), ..Padding::ZERO }));
        }
        let marked = self.marked_targets();
        for (side, title) in [(Side::Prefix, "craft.prefixes"), (Side::Suffix, "craft.suffixes")] {
            let max = craft::side_cap_with(&item.base, &item.mods, side, Rarity::Rare);
            let mods: Vec<(usize, &CraftMod)> = item.mods.iter().enumerate().filter(|(_, m)| m.row.gen == side).collect();
            // Os alvos deste lado que ainda não estão no item.
            let wanted: Vec<usize> = (0..self.targets.len())
                .filter(|&i| self.targets[i].side() == side)
                .filter(|&i| !item.mods.iter().any(|m| self.targets[i].accepts(&m.row, &self.tiers)))
                .collect();
            let used = mods.len() + wanted.len();
            let count = dict.tp("plan.sideCount", &[("n", &used.to_string()), ("max", &max.to_string())]);
            body = body.push(side_head(theme, dict.t(title), count));
            for (index, m) in mods {
                body = body.push(self.item_mod(theme, dict, lang, index, m));
            }
            let mut boxes = Column::new().spacing(theme.px(6.0)).padding(Padding { top: theme.px(6.0), ..Padding::ZERO });
            for i in wanted {
                let (tag, ink, edge) = if marked.contains(&i) {
                    ("plan.guide.slot.marked", tk::OK, tk::OK)
                } else {
                    ("plan.guide.slot.missing", tk::COPPER_2, tk::COPPER_DIM)
                };
                let label = self.target_text(lang, &self.targets[i]).replace('\n', " / ");
                boxes = boxes.push(slot_box(theme, label, dict.t(tag), tk::TEXT, ink, edge));
            }
            for _ in used..max {
                boxes = boxes.push(slot_box(theme, dict.t("plan.guide.slot.free"), String::new(), tk::MUTED, tk::MUTED, tk::LINE_2));
            }
            body = body.push(boxes);
        }
        let mut notes = Column::new().spacing(theme.px(8.0)).padding(Padding { top: theme.px(12.0), ..Padding::ZERO });
        if check {
            notes = notes.push(self.check_line(theme, dict, lang));
        }
        for text in self.item_notes(dict, pasted) {
            notes = notes.push(note(theme, text, tk::MUTED));
        }
        notes = notes.push(note(theme, dict.t("plan.guide.slot.note"), tk::MUTED));
        card(Column::new().push(container(body.push(notes)).padding(theme.px(16.0))))
    }

    // ───────────────────────────── passo 2: dizer o que quer ─────────────────────────────

    /// O passo 2: os modificadores por assunto, a busca, o tier de cada alvo em palavras e o "Montar o plano".
    fn guide_targets<'a>(
        &'a self,
        theme: Theme,
        dict: Dictionary,
        pace: Pace,
        view: GameView<'_>,
        prices: Option<&CraftPrices>,
        unit: Unit,
    ) -> Element<'a, Up> {
        let left = self.guide_left(theme, Column::new().push(self.slots_card(theme, dict, view, true)));
        let Some(pasted) = &self.pasted else { return left };
        let lang = mod_lang(view);
        let title = column![
            text(dict.t("plan.guide.want.title")).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(tk::TITLE),
            line(theme, dict.t("plan.guide.want.sub"), tk::TEXT_2),
        ]
        .spacing(theme.px(4.0));
        let search = column![
            widgets::search_field(theme, &dict.t("plan.add"), &self.query, |q| Up::Plan(Message::Query(q))),
            self.search_results(theme, dict, lang),
        ];
        // O tier de cada alvo, com o que ele quer dizer.
        let mut tiers = Column::new()
            .push(text(dict.t("plan.guide.tier.title")).font(tk::body_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE))
            .push(note(theme, dict.t("plan.guide.tier.sub"), tk::MUTED))
            .push(Space::new().height(theme.px(8.0)))
            .push(widgets::hairline(tk::LINE));
        if self.targets.is_empty() {
            tiers = tiers.push(container(note(theme, dict.t("plan.guide.tier.none"), tk::MUTED)).padding(Padding::from([theme.px(8.0), 0.0])));
        }
        for index in 0..self.targets.len() {
            tiers = tiers.push(self.target_row(theme, dict, lang, pasted, index));
        }
        let foot = self
            .calc_foot(theme, dict, pace, view, prices, unit, dict.t("plan.guide.build"))
            .push(note(theme, dict.t("plan.guide.buildSub"), tk::MUTED));
        let page = Column::new()
            .spacing(theme.px(14.0))
            .push(title)
            .push(self.status_lines(theme, dict, view))
            .push(self.subjects(theme, dict, lang))
            .push(search)
            .push(plate(theme, tiers, tk::LINE).width(Length::Fill))
            .push(plate(theme, foot, tk::LINE).width(Length::Fill));
        let right = frame(theme, Self::guide_head(theme, dict.t("plan.step2")), super::super::scroll(theme, page.into()), None);
        row![left, right].spacing(theme.px(16.0)).height(Length::Fill).into()
    }

    /// Os modificadores que o item pode ter, por assunto: um clique pede (ou deixa de pedir) cada um.
    fn subjects<'a>(&'a self, theme: Theme, dict: Dictionary, lang: craft::ModLang) -> Element<'a, Up> {
        let mut groups = Column::new().spacing(theme.px(12.0));
        for (subject, (key, _)) in SUBJECTS.iter().enumerate() {
            let options: Vec<&TargetOption> = self.options.iter().filter(|o| subject_of(&o.best) == Some(subject)).collect();
            if options.is_empty() {
                continue;
            }
            let mut chips = Row::new().spacing(theme.px(6.0));
            for option in options.iter().take(SUBJECT_MAX) {
                chips = chips.push(self.subject_chip(theme, dict, lang, option));
            }
            let mut group = Column::new().spacing(theme.px(6.0)).push(eyebrow(theme, dict.t(key), tk::COPPER)).push(chips.wrap());
            if options.len() > SUBJECT_MAX {
                let more = (options.len() - SUBJECT_MAX).to_string();
                group = group.push(note(theme, dict.tp("plan.subject.more", &[("n", &more)]), tk::MUTED));
            }
            groups = groups.push(group);
        }
        plate(theme, groups, tk::LINE).width(Length::Fill).into()
    }

    /// Um tipo da lista por assunto: aceso quando já é alvo.
    fn subject_chip<'a>(&'a self, theme: Theme, dict: Dictionary, lang: craft::ModLang, option: &TargetOption) -> Element<'a, Up> {
        let on = self.targets.iter().any(|t| t.kind == option.kind);
        let side = dict.t(if option.side == Side::Prefix { "plan.prefix" } else { "plan.suffix" });
        let ink = if on { tk::FORGE_TEXT } else { tk::TEXT_2 };
        let face = row![
            widgets::glyph(theme, if on { Icon::Check } else { Icon::Plus }, theme.px(12.0), if on { tk::OK } else { tk::MUTED }),
            text(craft::generic_text(&option.best, lang).replace('\n', " / ")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(ink),
            text(side).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
        ]
        .spacing(theme.px(7.0))
        .align_y(iced::Alignment::Center);
        button(face)
            .padding(Padding::from([theme.px(5.0), theme.px(12.0)]))
            .on_press(Up::Plan(Message::Pick(option.kind.clone())))
            .style(move |_, status| button::Style {
                background: Some(if on {
                    tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM)
                } else {
                    Background::Color(if Touch::of(status).lit() { tk::PANEL_2 } else { tk::PANEL })
                }),
                text_color: ink,
                border: Border { color: if on { tk::COPPER } else { tk::LINE_2 }, width: 1.0, radius: Radius::new(tk::RADIUS_PILL) },
                ..Default::default()
            })
            .into()
    }

    // ───────────────────────────── passo 3: o plano ─────────────────────────────

    /// O passo 3: o item à esquerda, com as palavras do jogo, e o plano à direita (sem arriscar, ou arriscando).
    fn guide_plan<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, prices: Option<&CraftPrices>, unit: Unit) -> Element<'a, Up> {
        let left = self.guide_left(theme, Column::new().push(self.slots_card(theme, dict, view, false)).push(self.glossary(theme, dict)));
        let money = Money::new(unit, view, prices);
        let mut page = Column::new().spacing(theme.px(14.0));
        // O andamento da conta e o aviso de conta velha, com o botão de cada um.
        let mut status = Row::new().spacing(theme.px(12.0)).align_y(iced::Alignment::Center);
        status = status.push(container(self.status_lines(theme, dict, view)).width(Length::Fill));
        if self.run.is_some() {
            status = status.push(widgets::small_action_btn(theme, Icon::Hide, dict.t("plan.cancel"), Up::Plan(Message::Cancel)));
        } else if self.stale && self.can_calc() {
            status = status.push(widgets::small_btn(theme, dict.t("plan.guide.redo"), Up::Plan(Message::Calc), true));
        }
        if self.run.is_some() || self.stale || self.note.is_some() {
            page = page.push(status);
        }
        page = page.push(if self.risk { self.risk_plan(theme, dict, view, &money) } else { self.safe_plan(theme, dict, view, &money) });
        let mut links =
            Row::new().spacing(theme.px(24.0)).push(widgets::accent_link(theme, dict.t("plan.guide.all"), Up::Plan(Message::View(View::Recipes))));
        if let Some(result) = self.slots_result().filter(|r| r.finished > 0 && self.run.is_none()) {
            links = links.push(widgets::accent_link(theme, dict.t("plan.guide.train"), Up::Plan(Message::Example(recipe_key(&result.spec)))));
        }
        page = page.push(links.wrap());
        let right = frame(theme, Self::guide_head(theme, dict.t("plan.step3")), super::super::scroll(theme, page.into()), None);
        row![left, right].spacing(theme.px(16.0)).height(Length::Fill).into()
    }

    /// "Palavras do jogo": o que o plano cita, numa frase cada.
    fn glossary<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Up> {
        let mut body = Column::new().spacing(theme.px(8.0)).push(eyebrow(theme, dict.t("plan.guide.words"), tk::COPPER));
        for key in ["plan.guide.words.sides", "plan.guide.words.essence", "plan.guide.words.desecrate", "plan.guide.words.omen"] {
            body = body.push(note(theme, dict.t(key), tk::TEXT_2));
        }
        highlight(theme, body.into(), tk::LINE)
    }

    /// A cabeça do plano: a escolha do risco em palavras, o que dá para fazer e os números que importam.
    fn mode_banner<'a>(&'a self, theme: Theme, dict: Dictionary, title: String, sub: String, chips: Vec<(String, Color)>) -> Element<'a, Up> {
        let pills = widgets::filter_pills(
            theme,
            vec![
                (dict.t("plan.guide.mode.safe"), Up::Plan(Message::Risk(false))),
                (dict.t("plan.guide.mode.risk"), Up::Plan(Message::Risk(true))),
            ],
            Some(usize::from(self.risk)),
        );
        let top = row![container(eyebrow(theme, dict.t("plan.guide.mode"), tk::COPPER)).width(Length::Fill), pills]
            .spacing(theme.px(12.0))
            .align_y(iced::Alignment::Center);
        let mut body = Column::new()
            .spacing(theme.px(10.0))
            .push(top)
            .push(text(title).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE));
        if !sub.is_empty() {
            body = body.push(line(theme, sub, tk::TEXT_2));
        }
        if !chips.is_empty() {
            let mut tags = Row::new().spacing(theme.px(6.0));
            for (label, ink) in chips {
                tags = tags.push(widgets::state_pill(theme, label, Fs::Xs, ink));
            }
            body = body.push(tags.wrap());
        }
        highlight(theme, body.into(), tk::COPPER_DIM)
    }

    /// O plano sem risco: o roteiro da receita por vaga, passo a passo, e as saídas para o que ficou sem caminho seguro.
    fn safe_plan<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, money: &Money) -> Element<'a, Up> {
        let Some((result, outline)) = self.slots_result().and_then(|r| Some((r, r.outline.as_ref()?))) else {
            let key = if self.run.is_some() { "plan.guide.wait" } else { "plan.guide.noSafe" };
            return self.mode_banner(theme, dict, dict.t(key), String::new(), Vec::new());
        };
        let total = outline.sources.len();
        let safe = outline.sources.iter().filter(|s| s.safe()).count();
        let luck = outline.sources.iter().filter(|s| **s == Source::Luck).count();
        let none = outline.sources.iter().filter(|s| **s == Source::None).count();
        let steps = outline.steps.len();
        let done = self.done.iter().filter(|&&i| i < steps).count();
        let (title, sub) = if safe == total {
            (dict.t("plan.guide.safe.all"), dict.tp("plan.guide.safe.allSub", &[("n", &total.to_string())]))
        } else {
            let title = dict.tp("plan.guide.safe.some", &[("k", &safe.to_string()), ("n", &total.to_string())]);
            let sub = if outline.uncovered.is_empty() {
                dict.t("plan.guide.safe.luckSub")
            } else {
                dict.tp("plan.guide.safe.someSub", &[("targets", &self.target_names(view, outline.uncovered.iter().copied()))])
            };
            (title, sub)
        };
        let mut chips = vec![(dict.tp("plan.guide.chip.safe", &[("n", &safe.to_string())]), tk::OK)];
        if luck > 0 {
            chips.push((dict.tp("plan.guide.chip.luck", &[("n", &luck.to_string())]), tk::WARN));
        }
        if none > 0 {
            chips.push((dict.tp("plan.guide.chip.none", &[("n", &none.to_string())]), tk::DANGER));
        }
        if steps > 0 {
            chips.push((dict.tp("plan.guide.chip.done", &[("n", &done.to_string()), ("total", &steps.to_string())]), tk::TEXT_2));
        }
        let mut page = Column::new().spacing(theme.px(12.0)).push(self.mode_banner(theme, dict, title, sub, chips));
        // De que item o plano parte: o colado, ou uma base nova (e, quando o colado não fecha, o aviso de que recomeçar fecha).
        if result.spec.restart {
            page = page.push(note(theme, dict.t("plan.guide.safe.restart"), tk::WARN));
        } else if !result.complete() {
            let fresh = self.results.iter().find(|r| r.spec.id == RecipeId::Slots && r.spec.restart && r.complete());
            if let Some(moves) = fresh.and_then(|r| r.moves) {
                page = page.push(note(theme, dict.tp("plan.guide.safe.restartHint", &[("moves", &moves_text(dict, moves))]), tk::TEXT_2));
            }
        }
        for (index, step) in outline.steps.iter().enumerate() {
            page = page.push(self.safe_step(theme, dict, view, index, step));
        }
        if !outline.uncovered.is_empty() {
            page = page.push(self.exits(theme, dict, view, money, outline));
        }
        page.into()
    }

    /// Um passo do plano sem risco: o que usar, para quê, a chance e o que fazer se não vier; à esquerda, o visto para
    /// marcar como feito.
    fn safe_step<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, index: usize, step: &'a OutlineStep) -> Element<'a, Up> {
        let done = self.done.contains(&index);
        // A profanação sem o Omen of Light é uma tentativa só.
        let once = step.kind == StepKind::Desecrate && step.undo.is_none();
        let kind = step.kind.key().rsplit('.').next().unwrap_or_default();
        let names = self.target_names(view, step.targets.iter().copied());
        let undo = step.undo.as_ref().map(|u| self.step_text(dict, view, u)).unwrap_or_default();
        let tries = step.tries.unwrap_or(1).to_string();
        let params = [("targets", names.as_str()), ("undo", undo.as_str()), ("n", tries.as_str())];
        let goal = dict.tp(&format!("plan.guide.for.{kind}"), &params);
        let pct = chance_text(step.chance);
        let chance = match step.kind {
            StepKind::Fish | StepKind::Loop | StepKind::Spare | StepKind::Swap | StepKind::Last => Some("plan.guide.chance.use"),
            StepKind::Desecrate => Some("plan.guide.chance.bone"),
            StepKind::Regal => Some("plan.guide.chance.regal"),
            _ => None,
        }
        .map(|key| dict.tp(key, &[("pct", &pct)]));
        // O que fazer se não vier: só quando o passo sorteia e há o que dizer.
        let miss = match step.kind {
            StepKind::Desecrate if once => Some("plan.guide.miss.desecrateOnce".to_owned()),
            StepKind::Fish | StepKind::Loop | StepKind::Desecrate if undo.is_empty() => None,
            StepKind::Fish | StepKind::Loop | StepKind::Desecrate | StepKind::Spare | StepKind::Swap | StepKind::Last | StepKind::Regal => {
                Some(format!("plan.guide.miss.{kind}"))
            }
            _ => None,
        }
        .map(|key| dict.tp(&key, &params));
        let (pill, pill_ink) = match step.kind {
            StepKind::Essence | StepKind::Perfect | StepKind::Clear | StepKind::AnyMod | StepKind::Fill => ("plan.guide.pill.sure", tk::OK),
            StepKind::Desecrate if once => ("plan.guide.pill.once", tk::WARN),
            StepKind::Fish | StepKind::Loop | StepKind::Swap | StepKind::Desecrate => ("plan.guide.pill.repeat", tk::OK),
            StepKind::Spare | StepKind::Regal => ("plan.guide.pill.free", tk::TEXT_2),
            StepKind::Last => ("plan.guide.pill.luck", tk::WARN),
        };
        let side = theme.px(38.0);
        let tick = container(widgets::glyph(theme, Icon::Check, theme.px(16.0), if done { tk::OK } else { tk::with_alpha(tk::OK, 0.0) }))
            .width(Length::Fixed(side))
            .height(Length::Fixed(side))
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center);
        let check = button(tick).padding(0).on_press(Up::Plan(Message::Done(index))).style(move |_, status| button::Style {
            background: Some(Background::Color(if done {
                tk::with_alpha(tk::OK, 0.12)
            } else if Touch::of(status).lit() {
                tk::PANEL_2
            } else {
                tk::BG_2
            })),
            border: Border { color: if done { tk::OK } else { tk::COPPER_DIM }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        });
        let check = widgets::hint(theme, check, dict.t("plan.guide.mark"), iced::widget::tooltip::Position::Top);
        let icons = Row::new().spacing(theme.px(2.0)).extend(step_icon_list(theme, view, &step.step, theme.px(26.0)));
        let title = row![
            icons,
            text(self.step_text(dict, view, &step.step))
                .font(tk::body_font())
                .size(theme.fs(Fs::Md))
                .color(if done { tk::MUTED } else { tk::TITLE })
                .width(Length::Fill),
            widgets::state_pill(theme, dict.t(pill), Fs::Xs, pill_ink),
        ]
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center);
        let mut words = Column::new()
            .spacing(theme.px(4.0))
            .width(Length::Fill)
            .push(title)
            .push(fact(theme, dict.t("plan.guide.label.for"), goal, if done { tk::MUTED } else { tk::TEXT }));
        if let Some(chance) = chance {
            words = words.push(fact(theme, dict.t("plan.guide.label.chance"), chance, tk::TEXT_2));
        }
        if let Some(miss) = miss {
            words = words.push(fact(theme, dict.t("plan.guide.label.miss"), miss, tk::TEXT_2));
        }
        if step.lock > 0.0 {
            words = words.push(note(theme, dict.tp("plan.slot.lock", &[("pct", &chance_text(step.lock))]), tk::WARN));
        }
        plate(theme, row![check, words].spacing(theme.px(14.0)), if done { tk::with_alpha(tk::OK, 0.5) } else { tk::LINE })
            .width(Length::Fill)
            .into()
    }

    /// As três saídas para o que ficou sem caminho seguro, lado a lado: parar, tentar de novo sem risco (com o
    /// material que destrava) ou arriscar.
    fn exits<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, money: &Money, outline: &'a Outline) -> Element<'a, Up> {
        let option = |label: String, ink: Color, body: Column<'a, Up>| -> Element<'a, Up> {
            container(Column::new().spacing(theme.px(8.0)).push(eyebrow(theme, label, ink)).push(body))
                .width(Length::FillPortion(1))
                .padding(theme.px(14.0))
                .style(|_| container::Style {
                    background: Some(Background::Color(tk::PANEL_2)),
                    border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS) },
                    ..Default::default()
                })
                .into()
        };
        let stop = Column::new()
            .spacing(theme.px(6.0))
            .push(line(theme, dict.t("plan.guide.exits.stopSub"), tk::TEXT_2))
            .push(note(theme, dict.t("plan.guide.exits.stopCost"), tk::MUTED));

        let mut again = Column::new().spacing(theme.px(6.0));
        if outline.unlocks.is_empty() {
            again = again.push(line(theme, dict.t("plan.guide.exits.safeNone"), tk::MUTED));
        } else {
            again = again.push(line(theme, dict.t("plan.guide.exits.safeSub"), tk::TEXT_2));
            for material in &outline.unlocks {
                let price = match self.plan.as_ref().and_then(|plan| plan.prices.of(material)) {
                    Some(ex) => note(theme, money.exact(dict, ex), tk::MUTED),
                    None => note(theme, dict.t("craft.noPrice"), tk::WARN),
                };
                let mut face = Row::new().spacing(theme.px(8.0)).align_y(iced::Alignment::Center);
                face = face.extend(named_icon(view, material, theme.px(22.0)));
                let name = text(shown(view, material)).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT).width(Length::Fill);
                again = again
                    .push(face.push(name).push(price))
                    .push(widgets::small_btn(theme, dict.t("plan.guide.exits.have"), Up::Plan(Message::Unlock(material.clone())), false));
            }
        }

        let best = self.best_of(Level::Limited);
        let about = match best {
            Some(Ok(best)) => match &best.measured {
                Some(m) if m.gambles() => dict.tp(
                    "plan.guide.exits.riskSub",
                    &[("moves", &moves_text(dict, m.moves.unwrap_or(0.0))), ("n", &amount(dict, m.lost))],
                ),
                Some(m) => dict.tp("plan.guide.exits.riskNoLoss", &[("moves", &moves_text(dict, m.moves.unwrap_or(0.0)))]),
                None => dict.t("plan.guide.exits.riskWait"),
            },
            Some(Err(err)) => dict.tp(err.key(), &[("n", &craft_optimizer::MAX_TARGETS.to_string())]),
            None => dict.t("plan.guide.exits.riskWait"),
        };
        let mut bet = Column::new().spacing(theme.px(6.0)).push(line(theme, about, tk::TEXT_2));
        if matches!(best, Some(Ok(_))) {
            bet = bet.push(widgets::small_btn(theme, dict.t("plan.guide.exits.riskBtn"), Up::Plan(Message::Risk(true)), false));
        }

        let cards = row![
            option(dict.t("plan.guide.exits.stop"), tk::OK, stop),
            option(dict.t("plan.guide.exits.safe"), tk::COPPER, again),
            option(dict.t("plan.guide.exits.risk"), tk::DANGER, bet),
        ]
        .spacing(theme.px(12.0));
        let title = dict.tp("plan.guide.exits.title", &[("targets", &self.target_names(view, outline.uncovered.iter().copied()))]);
        highlight(
            theme,
            column![text(title).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE), cards].spacing(theme.px(12.0)).into(),
            tk::LINE,
        )
    }

    // ───────────────────────────── passo 3, arriscando ─────────────────────────────

    /// "Aceito arriscar para terminar": o melhor caminho que poupa o item, com o passo de agora em destaque. O jogador
    /// diz o que saiu (ou cola o item de novo) e o plano mostra o passo seguinte.
    fn risk_plan<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, money: &Money) -> Element<'a, Up> {
        let best = match self.best_of(Level::Limited) {
            None => {
                let key = if self.run.is_some() { "plan.guide.risk.wait" } else { "plan.best.notYet" };
                return self.mode_banner(theme, dict, dict.t(key), String::new(), Vec::new());
            }
            Some(Err(err)) => {
                let title = dict.tp(err.key(), &[("n", &craft_optimizer::MAX_TARGETS.to_string())]);
                return self.mode_banner(theme, dict, title, String::new(), Vec::new());
            }
            Some(Ok(best)) => best,
        };
        let mut chips = Vec::new();
        if let Some(m) = &best.measured {
            chips.push((dict.tp("plan.guide.risk.chip.moves", &[("moves", &moves_text(dict, m.moves.unwrap_or(0.0)))]), tk::TEXT_2));
            if let Some(p90) = m.moves_p90 {
                chips.push((dict.tp("plan.guide.risk.chip.p90", &[("moves", &steps_text(dict, p90))]), tk::TEXT_2));
            }
            chips.push(if m.gambles() {
                (dict.tp("plan.guide.risk.chip.lost", &[("n", &amount(dict, m.lost))]), tk::WARN)
            } else {
                (dict.t("plan.guide.risk.chip.noLoss"), tk::OK)
            });
            chips.push((money.about(dict, m.mean.unwrap_or(0.0)), tk::MUTED));
        }
        let mut page =
            Column::new().spacing(theme.px(12.0)).push(self.mode_banner(theme, dict, dict.t("plan.guide.risk.title"), dict.t("plan.guide.risk.sub"), chips));
        // O caminho longo demais: o aviso vem antes do passo, com o que fazer no lugar.
        let shortest = best.continue_moves.into_iter().chain(best.restart_moves).fold(f64::INFINITY, f64::min);
        if shortest.is_finite() && shortest > LONG_PATH {
            page = page.push(line(theme, dict.tp("plan.best.long", &[("n", &format!("{LONG_PATH:.0}"))]), tk::WARN));
        }
        let Some(step) = best.steps.first() else {
            return page.push(note(theme, dict.t("plan.best.noSteps"), tk::MUTED)).into();
        };
        page = page.push(self.bet_step(theme, dict, view, best, step));

        // O caminho inteiro, para saber onde se está.
        let mut path = Column::new().push(
            row![eyebrow(theme, dict.t("plan.guide.risk.path"), tk::COPPER), note(theme, dict.t("plan.guide.risk.pathSub"), tk::MUTED)]
                .spacing(theme.px(12.0))
                .align_y(iced::Alignment::Center),
        );
        for (n, each) in best.steps.iter().enumerate() {
            let uses = if each.chance >= 0.995 {
                dict.t("plan.best.sure")
            } else {
                dict.tp("plan.best.tries", &[("n", &amount(dict, each.uses))])
            };
            let words = column![
                line(theme, self.step_text(dict, view, &each.step), if n == 0 { tk::TITLE } else { tk::TEXT_2 }),
                note(theme, self.goal_text(dict, view, each), tk::MUTED),
            ]
            .width(Length::Fill);
            path = path.push(
                container(
                    row![container(note(theme, (n + 1).to_string(), tk::MUTED)).width(Length::Fixed(theme.px(20.0))), words, note(theme, uses, tk::MUTED)]
                        .spacing(theme.px(10.0))
                        .align_y(iced::Alignment::Center),
                )
                .padding(Padding::from([theme.px(7.0), 0.0])),
            );
            if n + 1 < best.steps.len() {
                path = path.push(widgets::hairline(tk::LINE));
            }
        }
        page.push(highlight(theme, path.into(), tk::LINE)).into()
    }

    /// O passo de agora do plano que arrisca: para que serve, o risco, as saídas com a chance de cada uma e, depois que
    /// o jogador diz o que saiu, o passo seguinte.
    fn bet_step<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, best: &'a BestPath, step: &'a PathStep) -> Element<'a, Up> {
        let risky = step.risk > craft_plan::LOST_EPS;
        let (pill, pill_ink) = if risky {
            ("plan.guide.pill.bet", tk::DANGER)
        } else if step.chance >= 0.995 {
            ("plan.guide.pill.sure", tk::OK)
        } else {
            ("plan.guide.pill.free", tk::TEXT_2)
        };
        let icons = Row::new().spacing(theme.px(2.0)).extend(step_icon_list(theme, view, &step.step, theme.px(28.0)));
        let title = row![
            eyebrow(theme, dict.t("plan.guide.risk.now"), tk::COPPER),
            icons,
            text(self.step_text(dict, view, &step.step)).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TITLE).width(Length::Fill),
            widgets::state_pill(theme, dict.t(pill), Fs::Xs, pill_ink),
        ]
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center);
        let mut words = Column::new()
            .spacing(theme.px(6.0))
            .push(title)
            .push(fact(theme, dict.t("plan.guide.label.for"), self.goal_text(dict, view, step), tk::TEXT));
        if risky {
            let risk = dict.tp("plan.best.risk", &[("n", &chance_text(step.risk))]);
            words = words.push(fact(theme, dict.t("plan.guide.label.risk"), risk, tk::WARN));
        }

        // As saídas: a que o passo busca e os "se". Cada uma é um botão: o jogador diz o que saiu.
        let had = step.before.targets.iter().filter(|&&t| t == 1).count();
        let mut outs = Row::new().spacing(theme.px(6.0));
        outs = outs.push(self.outcome_btn(theme, 0, step.chance, dict.t("plan.guide.risk.ok"), self.goal_text(dict, view, step), tk::OK));
        for (k, branch) in step.branches.iter().enumerate() {
            let toss = !branch.facts.new_base && branch.facts.targets.contains(&1) && branch.then == Some(Step::NewBase);
            let lost = branch.facts.targets.iter().filter(|&&t| t == 1).count() < had;
            let label = dict.t(if toss { "plan.guide.risk.toss" } else { "plan.guide.risk.other" });
            let ink = if toss || lost { tk::DANGER } else { tk::WARN };
            outs = outs.push(self.outcome_btn(theme, k + 1, branch.chance, label, self.facts_text(dict, &branch.facts), ink));
        }
        words = words.push(Space::new().height(theme.px(4.0))).push(line(theme, dict.t("plan.guide.risk.outcomes"), tk::TITLE)).push(outs);

        // O passo seguinte, pelo que o jogador disse que saiu.
        if let Some(which) = self.outcome {
            let next: Option<&Step> = if which == 0 {
                best.steps.get(1).map(|s| &s.step)
            } else {
                step.branches.get(which - 1).and_then(|branch| branch.then.as_ref())
            };
            let toss = which > 0
                && step.branches.get(which - 1).is_some_and(|b| !b.facts.new_base && b.facts.targets.contains(&1) && b.then == Some(Step::NewBase));
            let mut after = Column::new().spacing(theme.px(4.0)).push(eyebrow(theme, dict.t("plan.guide.risk.next"), if toss { tk::DANGER } else { tk::OK }));
            match next {
                Some(_) if toss => {
                    let (base, ilvl) = self.new_base_words(view);
                    after = after.push(line(theme, dict.tp("plan.best.toss", &[("base", &base), ("ilvl", &ilvl)]), tk::DANGER));
                }
                Some(next) => {
                    let icons = Row::new().spacing(theme.px(2.0)).extend(step_icon_list(theme, view, next, theme.px(24.0)));
                    after = after.push(
                        row![icons, line(theme, self.step_text(dict, view, next), tk::TITLE)].spacing(theme.px(8.0)).align_y(iced::Alignment::Center),
                    );
                    let why = self.step_why(dict, view, next, None);
                    if !why.is_empty() {
                        after = after.push(note(theme, why, tk::TEXT_2));
                    }
                }
                None => after = after.push(line(theme, dict.t("plan.guide.risk.done"), tk::OK)),
            }
            words = words.push(highlight(theme, after.into(), if toss { tk::DANGER } else { tk::OK }));
        }
        let again = row![
            container(note(theme, dict.t("plan.guide.risk.paste"), tk::MUTED)).width(Length::Fill),
            widgets::small_action_btn(theme, Icon::Copy, dict.t("plan.guide.risk.pasteBtn"), Up::Plan(Message::Paste)),
        ]
        .spacing(theme.px(12.0))
        .align_y(iced::Alignment::Center);
        plate(theme, words.push(again), tk::COPPER_DIM).width(Length::Fill).into()
    }

    /// Uma saída do passo de agora: a chance em destaque, o nome e a situação do item. Um clique diz "foi isto que saiu".
    fn outcome_btn<'a>(&'a self, theme: Theme, which: usize, chance: f64, label: String, about: String, ink: Color) -> Element<'a, Up> {
        let chosen = self.outcome == Some(which);
        let face = column![
            text(format!("{}%", chance_text(chance))).font(tk::body_font()).size(theme.fs(Fs::Lg)).color(ink),
            text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT),
            text(about).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
        ]
        .spacing(theme.px(1.0))
        .width(Length::Fill);
        button(face)
            .width(Length::FillPortion(1))
            .padding(Padding::from([theme.px(8.0), theme.px(12.0)]))
            .on_press(Up::Plan(Message::Outcome(which)))
            .style(move |_, status| button::Style {
                background: Some(Background::Color(if chosen || Touch::of(status).lit() { tk::PANEL_2 } else { tk::BG_2 })),
                text_color: tk::TEXT,
                border: Border { color: if chosen { tk::COPPER } else { tk::with_alpha(ink, 0.55) }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            })
            .into()
    }
}
