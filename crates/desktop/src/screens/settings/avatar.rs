//! The avatar picker of the profile page: character, face and colour (TRK-270).
//!
//! Owns: `Tracklet::render_avatar_picker`, `set_my_avatar`, `set_my_color`.
//! Entry points: `render_avatar_picker` (profile page). Every click writes at once, as a row of
//! `UserAvatar` or the `color` of the user, so a choice shows up on all screens and devices.
//! Depends on: `data::avatars`, `shared::pick_tile`.
use super::*;
use crate::data::{AVATAR_COLORS, avatar_op, pick_at_random};
use crate::i18n;
use crate::screens::shared::pick_tile::pick_tile;
use gpui::{Div, Stateful};
use model::{CHARACTERS, FACES};

impl Tracklet {
    /// Keep the face and change the character, or the other way round; `None` keeps what shows.
    pub(crate) fn set_my_avatar(&mut self, character: &str, face: &str, cx: &mut Context<Self>) {
        let me = self.me;
        let exists = self.sync.read(|c| {
            c.pool
                .get(ModelKind::UserAvatar, model::user_avatar_id(me))
                .is_some()
        });
        self.mutate(vec![avatar_op(exists, me, character, face)], cx);
    }

    /// Change the colour the person is drawn in.
    pub(crate) fn set_my_color(&mut self, hex: String, cx: &mut Context<Self>) {
        let mut f = Fields::new();
        f.insert("color".into(), Value::Str(hex));
        self.mutate(
            vec![Op::Update {
                model: ModelKind::User,
                id: self.me,
                fields: f,
            }],
            cx,
        );
    }

    /// Preview, i18n::t(i18n::MAC_SETTINGS_RANDOM) button and the three rows of choices.
    pub(crate) fn render_avatar_picker(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let Some(me) = self.lookup.users.get(&self.me).cloned() else {
            return div().into_any_element();
        };
        let (cur_c, cur_f) = (me.character, me.face);
        let row_label = |text: &'static str| {
            div()
                .w(px(72.))
                .flex_none()
                .text_size(t.text.small)
                .text_color(t.colors.text_tertiary)
                .child(text)
        };
        let characters = CHARACTERS.iter().enumerate().map(|(i, c)| {
            let c: &'static str = c;
            pick_tile(
                ("av-char", i),
                i18n::fill(i18n::t(i18n::MAC_SETTINGS_CHARACTER), "n", c),
                c == cur_c,
                40.,
                ui::companion(c, cur_f, me.color.h, false, 30.),
                cx,
            )
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.set_my_avatar(c, cur_f, cx)),
            )
        });
        let faces = FACES.iter().enumerate().map(|(i, f)| {
            let f: &'static str = f;
            pick_tile(
                ("av-face", i),
                i18n::fill(i18n::t(i18n::MAC_SETTINGS_FACE), "n", f),
                f == cur_f,
                40.,
                ui::companion("cat", f, me.color.h, false, 30.),
                cx,
            )
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.set_my_avatar(cur_c, f, cx)),
            )
        });
        let colors = AVATAR_COLORS.iter().enumerate().map(|(i, c)| {
            let hex = hex_string(*c);
            let color = parse_hex(&hex);
            let on = (color.h - me.color.h).abs() < 0.004;
            swatch(("av-color", i), color, on, cx).on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.set_my_color(hex.clone(), cx)),
            )
        });
        let tiles = |label: &'static str, items: Vec<Stateful<Div>>| {
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(row_label(label))
                .children(items)
        };
        div()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(ui::companion(cur_c, cur_f, me.color.h, false, 48.))
                    .child(
                        div()
                            .flex_1()
                            .text_size(t.text.title)
                            .font_weight(FontWeight(500.))
                            .child(i18n::t(i18n::MAC_SETTINGS_YOUR_AVATAR)),
                    )
                    .child(
                        button(
                            "av-random",
                            i18n::t(i18n::MAC_SETTINGS_RANDOM),
                            BtnKind::Ghost,
                            false,
                            cx,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                let (c, f) = pick_at_random(Uuid::now_v7().as_u128());
                                this.set_my_avatar(c, f, cx)
                            },
                        )),
                    ),
            )
            .child(tiles(
                i18n::t(i18n::MAC_SETTINGS_CHARACTER2),
                characters.collect(),
            ))
            .child(tiles(i18n::t(i18n::MAC_SETTINGS_FACE2), faces.collect()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(row_label(i18n::t(i18n::MAC_SETTINGS_COLOUR)))
                    .children(colors),
            )
            .into_any_element()
    }
}
