//! The « Utilisateurs » page (lot D-26r): the user's own account (its full name, picture,
//! password and type), the other accounts (a password given, made an administrator or a
//! standard account, removed with or without their folder) and a new account added. One form open at a time, under what it changes; what went wrong is said
//! under it. No board draws this page: it follows the rules of the others.

use iced::widget::{Column, column, container, image, row, space};
use iced::{Alignment, Element, Length};
use sherlock_ui::component as ui;
use sherlock_ui::control_room::{self as cr, texts as t};
use sherlock_ui::icon::Icon;
use sherlock_ui::{color, ellipsis::ellipsis, metrics, theme, typography};

use crate::app::{App, Message};
use crate::search::Setting;
use crate::users::{Account, Form, Msg, Read, Target, form_problem, form_ready};
use crate::view::{busy_line, error_line};

fn us(message: Msg) -> Message {
    Message::Users(message)
}

/// A line of the page in `tint`, small: what went wrong, what was done.
fn note<'a>(text: impl Into<String>, tint: color::Color) -> Element<'a, Message> {
    ui::body(text.into())
        .size(typography::SMALL_SIZE)
        .color(tint)
        .into()
}

fn buttons<'a>(buttons: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    row(buttons)
        .spacing(metrics::GAP_TIGHT * 3.0)
        .align_y(Alignment::Center)
        .into()
}

impl App {
    pub(crate) fn users_page(&self, width: f32) -> Vec<Element<'_, Message>> {
        let read = match &self.users.read {
            Some(Ok(read)) => read,
            other => {
                let text = match other {
                    None => t::USERS_LOADING,
                    _ => t::USERS_UNAVAILABLE,
                };
                let line = container(ui::description(text)).padding([metrics::GAP_ICON, 0.0]);
                return vec![self.card(None, vec![line.into()])];
            }
        };
        let me = self.users.me;
        let mine = read.accounts.iter().find(|a| Some(a.uid) == me);
        let mut cards = Vec::new();
        if let Some(account) = mine {
            cards.push(self.own_account(read, account, width));
        }
        cards.push(self.other_accounts(read, width));
        cards
    }

    /// An account's picture, round; a person's glyph without one.
    fn avatar(&self, read: &Read, account: &Account, side: f32) -> Element<'_, Message> {
        match read.pictures.get(&account.path) {
            Some(picture) => image(picture.clone())
                .width(side)
                .height(side)
                .border_radius(side / 2.0)
                .opacity(color::opacity())
                .into(),
            None => {
                let glyph = ui::icon(
                    Icon::Person,
                    side * cr::AVATAR_GLYPH,
                    color::palette().text_secondary,
                );
                container(glyph)
                    .center(side)
                    .style(theme::avatar(side))
                    .into()
            }
        }
    }

    /// The picture, the name and « camille · Administrateur » of an account.
    fn account_head<'a>(
        &'a self,
        read: &'a Read,
        account: &'a Account,
        side: f32,
    ) -> Element<'a, Message> {
        let p = color::palette();
        let texts = column![
            ellipsis(account.shown()).font(typography::UI_MEDIUM),
            ellipsis(t::account_line(&account.login, account.admin))
                .size(typography::SMALL_SIZE)
                .color(p.text_secondary),
        ]
        .width(Length::Fill);
        row![self.avatar(read, account, side), texts]
            .spacing(metrics::GAP_ROW)
            .align_y(Alignment::Center)
            .into()
    }

    /// What the last change of `target` came to, if it went wrong; « Mot de passe changé »
    /// once a password was.
    fn outcome(&self, target: &Target) -> Option<Element<'_, Message>> {
        if self.users.busy.as_ref() == Some(target) {
            return Some(busy_line(t::WORKING));
        }
        let (at, result) = self.users.outcome.as_ref()?;
        if at != target {
            return None;
        }
        let p = color::palette();
        match result {
            Err(failure) => Some(error_line(failure.text())),
            Ok(()) if self.users.password_changed => {
                Some(note(t::PASSWORD_CHANGED.get(), p.accent_text))
            }
            Ok(()) => None,
        }
    }

    /// The form's problem, if any, under it.
    fn form_note(&self) -> Option<Element<'_, Message>> {
        let problem = form_problem(&self.users.form, self.users.accounts())?;
        Some(note(problem, color::palette().salmon_text))
    }

    /// « Enregistrer » (or `submit`) and « Annuler » under a form.
    fn form_buttons(&self, submit: &'static str) -> Element<'_, Message> {
        let users = &self.users;
        let ready = users.busy.is_none() && form_ready(&users.form, users.accounts());
        buttons(vec![
            ui::primary_button(submit, ready.then(|| us(Msg::Submit))).into(),
            ui::secondary_button(t::CANCEL.get(), Some(us(Msg::Cancel))).into(),
        ])
    }

    /// The fields of a password: the current one when it is the user's own, the new one twice.
    fn password_form(&self) -> Option<Element<'_, Message>> {
        let Form::Password {
            own,
            current,
            new,
            again,
            ..
        } = &self.users.form
        else {
            return None;
        };
        let mut fields = Column::new().spacing(metrics::GAP_TIGHT * 3.0);
        if *own {
            let field = ui::text_field(
                t::CURRENT_PASSWORD.get(),
                current.as_str(),
                Some(|s| us(Msg::Current(s))),
            )
            .secure(true)
            .on_submit(us(Msg::Submit));
            fields = fields.push(field);
        }
        let new = ui::text_field(
            t::NEW_PASSWORD.get(),
            new.as_str(),
            Some(|s| us(Msg::New(s))),
        )
        .secure(true)
        .on_submit(us(Msg::Submit));
        let again = ui::text_field(
            t::PASSWORD_AGAIN.get(),
            again.as_str(),
            Some(|s| us(Msg::Again(s))),
        )
        .secure(true)
        .on_submit(us(Msg::Submit));
        fields = fields.push(new).push(again);
        if let Some(problem) = self.form_note() {
            fields = fields.push(problem);
        }
        Some(fields.push(self.form_buttons(t::SAVE.get())).into())
    }

    /// The user's own account: its head, then its full name, picture and password.
    fn own_account<'a>(
        &'a self,
        read: &'a Read,
        account: &'a Account,
        width: f32,
    ) -> Element<'a, Message> {
        let users = &self.users;
        let free = users.busy.is_none();
        let path = &account.path;
        let mut lines = vec![
            container(self.account_head(read, account, cr::AVATAR_SIZE))
                .padding([metrics::GAP_ICON, 0.0])
                .into(),
        ];

        let edit =
            ui::secondary_button(t::EDIT.get(), free.then(|| us(Msg::EditName(path.clone()))));
        let name = row![ellipsis(account.shown()), edit]
            .spacing(metrics::GAP_ROW)
            .align_y(Alignment::Center);
        lines.push(self.row(
            Setting::AccountName,
            width,
            t::FULL_NAME_HELP.get(),
            name.into(),
            false,
        ));
        if let Form::Name { path: edited, text } = &users.form
            && edited == path
        {
            let field = ui::text_field(t::FULL_NAME.get(), text, Some(|s| us(Msg::Name(s))))
                .on_submit(us(Msg::Submit))
                .width(Length::Fill);
            let mut form = Column::new().push(field).spacing(metrics::GAP_TIGHT * 3.0);
            if let Some(problem) = self.form_note() {
                form = form.push(problem);
            }
            lines.push(form.push(self.form_buttons(t::SAVE.get())).into());
        }

        let has_picture = account.icon.is_some();
        let picture = buttons(vec![
            ui::secondary_button(
                t::CHOOSE_PICTURE.get(),
                free.then(|| us(Msg::ChoosePicture(path.clone()))),
            )
            .into(),
            ui::secondary_button(
                t::REMOVE_PICTURE.get(),
                (free && has_picture).then(|| us(Msg::RemovePicture(path.clone()))),
            )
            .into(),
        ]);
        lines.push(self.row(
            Setting::AccountPicture,
            width,
            t::PICTURE_HELP.get(),
            picture,
            false,
        ));

        let change = ui::secondary_button(
            t::CHANGE_PASSWORD.get(),
            free.then(|| us(Msg::EditPassword(path.clone()))),
        );
        lines.push(self.row(
            Setting::AccountPassword,
            width,
            t::PASSWORD_HELP.get(),
            change.into(),
            false,
        ));
        if matches!(&users.form, Form::Password { path: edited, .. } if edited == path)
            && let Some(form) = self.password_form()
        {
            lines.push(form);
        }
        lines.extend(self.own_type(account, width));
        if let Some(outcome) = self.outcome(&Target::Account(path.clone())) {
            lines.push(outcome);
        }
        self.card(Some(t::YOUR_ACCOUNT.get()), lines)
    }

    /// The user's own type (lot D-26u): « Administrateur » or « Standard », never standard when
    /// the last administrator; becoming standard asked first.
    fn own_type<'a>(&'a self, account: &'a Account, width: f32) -> Vec<Element<'a, Message>> {
        let users = &self.users;
        let free = users.busy.is_none();
        let path = &account.path;
        let cannot = users.cannot_demote(account);
        let set = |admin| {
            let change = Msg::SetAdmin {
                path: path.clone(),
                admin,
            };
            // The chosen one stays pressable (nothing changes), so that it does not look off.
            (free && (admin || !account.admin || cannot.is_none())).then(|| us(change))
        };
        let kinds = vec![
            (t::ADMINISTRATOR.get(), account.admin, set(true)),
            (t::STANDARD.get(), !account.admin, set(false)),
        ];
        let help = t::MAKE_ADMIN_HELP.get();
        let mut lines = vec![self.row(
            Setting::AccountType,
            width,
            help,
            ui::segmented(kinds),
            true,
        )];
        if let Some(reason) = cannot {
            lines.push(note(reason, color::palette().text_secondary));
        }
        if matches!(&users.form, Form::Demote { path: asked } if asked == path) {
            let ask = column![
                ui::body(t::DEMOTE_QUESTION.get()),
                note(t::DEMOTE_HELP.get(), color::palette().text_secondary),
                buttons(vec![
                    ui::danger_button(t::DEMOTE.get(), free.then(|| us(Msg::Submit))).into(),
                    ui::secondary_button(t::CANCEL.get(), Some(us(Msg::Cancel))).into(),
                ]),
            ]
            .spacing(metrics::GAP_TIGHT * 2.0);
            lines.push(ask.into());
        }
        lines
    }

    /// The other accounts, each with its password and its removal, then a new account.
    fn other_accounts<'a>(&'a self, read: &'a Read, width: f32) -> Element<'a, Message> {
        let me = self.users.me;
        let help = t::OTHER_ACCOUNTS_HELP.get();
        let mut lines = vec![self.row(Setting::OtherAccounts, width, help, space().into(), false)];
        let others: Vec<&Account> = read.accounts.iter().filter(|a| Some(a.uid) != me).collect();
        if others.is_empty() {
            let none =
                container(ui::description(t::NO_OTHER_ACCOUNT)).padding([metrics::GAP_ICON, 0.0]);
            lines.push(none.into());
        }
        for account in others {
            lines.push(self.other_account(read, account));
        }
        lines.push(self.new_account(width));
        self.card(None, lines)
    }

    /// Another account: its head, « Mot de passe… », « Rendre administrateur » or « Rendre
    /// standard » and « Retirer… », and the form open on it.
    fn other_account<'a>(&'a self, read: &'a Read, account: &'a Account) -> Element<'a, Message> {
        let users = &self.users;
        let free = users.busy.is_none();
        let path = &account.path;
        let cannot = users.cannot_remove(account);
        let (kind, admin) = match account.admin {
            true => (t::MAKE_STANDARD.get(), false),
            false => (t::MAKE_ADMINISTRATOR.get(), true),
        };
        let demotable = admin || users.cannot_demote(account).is_none();
        let set = Msg::SetAdmin {
            path: path.clone(),
            admin,
        };
        let actions = buttons(vec![
            ui::secondary_button(
                t::SET_PASSWORD.get(),
                free.then(|| us(Msg::EditPassword(path.clone()))),
            )
            .into(),
            ui::secondary_button(kind, (free && demotable).then(|| us(set))).into(),
            ui::secondary_button(
                t::REMOVE_ACCOUNT.get(),
                (free && cannot.is_none()).then(|| us(Msg::AskRemove(path.clone()))),
            )
            .into(),
        ]);
        let mut lines = column![self.account_head(read, account, cr::AVATAR_SMALL), actions]
            .spacing(metrics::GAP_ICON);
        if let Some(reason) = cannot {
            lines = lines.push(note(reason, color::palette().text_secondary));
        }
        match &users.form {
            Form::Password { path: edited, .. } if edited == path => {
                lines = lines.push(ui::body(t::password_for(account.shown())));
                if let Some(form) = self.password_form() {
                    lines = lines.push(form);
                }
            }
            Form::Remove { path: removed } if removed == path => {
                let keep = Msg::Remove {
                    path: path.clone(),
                    keep_home: true,
                };
                let delete = Msg::Remove {
                    path: path.clone(),
                    keep_home: false,
                };
                lines = lines.push(
                    column![
                        ui::body(t::remove_question(account.shown())),
                        note(t::REMOVE_HELP.get(), color::palette().text_secondary),
                        buttons(vec![
                            ui::secondary_button(t::KEEP_HOME.get(), free.then(|| us(keep))).into(),
                            ui::danger_button(t::DELETE_HOME.get(), free.then(|| us(delete)))
                                .into(),
                            ui::secondary_button(t::CANCEL.get(), Some(us(Msg::Cancel))).into(),
                        ]),
                    ]
                    .spacing(metrics::GAP_TIGHT * 2.0),
                );
            }
            _ => {}
        }
        if let Some(outcome) = self.outcome(&Target::Account(path.clone())) {
            lines = lines.push(outcome);
        }
        container(lines).padding([metrics::GAP_ICON, 0.0]).into()
    }

    /// « Ajouter un compte », and its form once asked: full name, username, password twice,
    /// administrator or not.
    fn new_account(&self, width: f32) -> Element<'_, Message> {
        let users = &self.users;
        let free = users.busy.is_none();
        let add = ui::secondary_button(t::ADD_ELLIPSIS.get(), free.then(|| us(Msg::StartAdd)));
        let head = self.row(
            Setting::AddAccount,
            width,
            t::ADD_ACCOUNT_HELP.get(),
            add.into(),
            false,
        );
        let Form::Add(new) = &users.form else {
            let mut lines = column![head];
            if let Some(outcome) = self.outcome(&Target::New) {
                lines = lines.push(outcome);
            }
            return lines.into();
        };
        let name = ui::text_field(t::FULL_NAME.get(), &new.name, Some(|s| us(Msg::Name(s))))
            .on_submit(us(Msg::Submit));
        let login = ui::text_field(t::LOGIN.get(), &new.login, Some(|s| us(Msg::Login(s))))
            .on_submit(us(Msg::Submit));
        let password = ui::text_field(
            t::NEW_PASSWORD.get(),
            new.password.as_str(),
            Some(|s| us(Msg::New(s))),
        )
        .secure(true)
        .on_submit(us(Msg::Submit));
        let again = ui::text_field(
            t::PASSWORD_AGAIN.get(),
            new.again.as_str(),
            Some(|s| us(Msg::Again(s))),
        )
        .secure(true)
        .on_submit(us(Msg::Submit));
        let admin = ui::setting_row(
            t::MAKE_ADMIN.get(),
            t::MAKE_ADMIN_HELP.get(),
            ui::toggle(new.admin, Some(|on| us(Msg::Admin(on)))),
        );
        let mut form = column![
            name,
            login,
            note(t::LOGIN_HELP.get(), color::palette().text_secondary),
            password,
            again,
            admin,
        ]
        .spacing(metrics::GAP_TIGHT * 3.0);
        if let Some(problem) = self.form_note() {
            form = form.push(problem);
        }
        form = form.push(self.form_buttons(t::ADD.get()));
        if let Some(outcome) = self.outcome(&Target::New) {
            form = form.push(outcome);
        }
        column![head, form]
            .spacing(metrics::GAP_ICON)
            .padding(iced::Padding::default().bottom(metrics::GAP_ICON))
            .into()
    }
}
