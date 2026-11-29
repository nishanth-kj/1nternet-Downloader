//! Modal dialogs shown over the main window.

use crate::ui::i18n::{self, tr};
use crate::config::system::{
    APP_VERSION, MAX_CONCURRENT_DOWNLOADS, MAX_RETRIES_LIMIT, MAX_SEGMENTS, MIN_CONCURRENT_DOWNLOADS, MIN_RETRIES,
    MIN_SEGMENTS,
};
use crate::model::DownloadStatus;
use crate::ui::app::{add_url_input_id, Dialog, IcedApp, Message, OptionsTab};
use crate::ui::format::{self, CategoryGlyph, FileCategory};
use crate::ui::theme::{Accent, ThemeMode};
use crate::services::{WebUiServiceImpl, WebUiServiceTrait};
use crate::ui::view::{flat_button, icon, input_style, panel, primary_button, secondary_button, status_label};
use iced::widget::text::Wrapping;
use iced::widget::{
    button, checkbox, column, container, horizontal_rule, horizontal_space, pick_list, row, scrollable, text,
    text_editor, text_input, vertical_rule,
};
use iced::{Alignment, Background, Border, Color, Element, Length};
#[allow(unused_imports)]
use iced::widget::Space;

/// Corner radius of every dialog (the title bar rounds its top to match).
const DIALOG_RADIUS: f32 = 8.0;

impl IcedApp {
    pub(super) fn view_dialog<'a>(&'a self, dialog: &'a Dialog) -> Element<'a, Message> {
        match dialog {
            Dialog::AddUrl => self.dialog_add(),
            Dialog::Batch => self.dialog_batch(),
            Dialog::Options => self.dialog_options(),
            Dialog::ConfirmDelete(ids) => self.dialog_delete(ids),
            Dialog::Properties(id) => self.dialog_properties(*id),
            Dialog::Complete(id) => self.dialog_complete(*id),
            Dialog::TorrentDetails(id) => self.dialog_torrent_details(*id),
            Dialog::CreateTorrent => self.dialog_create_torrent(),
            Dialog::About => self.dialog_about(),
            Dialog::Statistics => self.dialog_statistics(),
            Dialog::EditTags(ids) => self.dialog_edit_tags(ids),
            Dialog::Grabber => self.dialog_grabber(),
            Dialog::AddSearchPlugin => self.dialog_add_search_plugin(),
            Dialog::SearchPlugins => self.dialog_search_plugins(),
            Dialog::Category(ids) => self.dialog_category(ids),
            Dialog::Prompt(kind, _) => self.dialog_prompt(*kind),
            Dialog::ConfirmExit => self.dialog_confirm_exit(),
            Dialog::TextView(title, body) => self.dialog_text_view(title, body),
        }
    }

    pub(super) fn dialog_frame<'a>(
        &self,
        title: String,
        width: f32,
        body: Element<'a, Message>,
        footer: Element<'a, Message>,
    ) -> Element<'a, Message> {
        self.dialog_frame_icon("", title, width, body, footer)
    }

    /// Dialog with an icon and title in the top-left corner and ✕ in the top-right.
    pub(super) fn dialog_frame_icon<'a>(
        &self,
        glyph: &'static str,
        title: String,
        width: f32,
        body: Element<'a, Message>,
        footer: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let p = self.palette;
        let title = tr(&title);
        let title_bar = container(
            i18n::row(vec![
                icon(glyph, 13.0, p.accent).into(),
                text(title).size(13).shaping(i18n::shaping()).align_x(i18n::align_x()).into(),
                horizontal_space().into(),
                button(icon("\u{E8BB}", 11.0, p.text)).padding([2, 8]).on_press(Message::CloseDialog).style(flat_button(p, false)).into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([6, 12])
        .style(move |_t| container::Style {
            background: Some(Background::Color(p.toolbar)),
            text_color: Some(p.text),
            // Round the top to match the dialog's corners; the bottom meets the body.
            // Same colour and width as the dialog's border, so the header's edge lines
            // up with it on every side, including the line under the title.
            border: Border {
                color: p.border,
                width: 1.0,
                radius: iced::border::Radius {
                    top_left: DIALOG_RADIUS,
                    top_right: DIALOG_RADIUS,
                    bottom_right: 0.0,
                    bottom_left: 0.0,
                },
            },
            ..Default::default()
        });

        container(
            column![
                title_bar,
                container(body).padding([14, 16]),
                horizontal_rule(1),
                container(footer).padding([10, 16]),
            ]
            .width(Length::Fixed(width)),
        )
        .style(move |_t| container::Style {
            background: Some(Background::Color(p.background)),
            text_color: Some(p.text),
            border: Border { color: p.border, width: 1.0, radius: DIALOG_RADIUS.into() },
            shadow: iced::Shadow {
                color: Color { a: 0.35, ..Color::BLACK },
                offset: iced::Vector::new(0.0, 6.0),
                blur_radius: 24.0,
            },
        })
        .into()
    }

    fn label<'a>(&self, s: &'a str) -> Element<'a, Message> {
        text(tr(s)).size(11.5).color(self.palette.muted).width(Length::Fixed(120.0)).shaping(i18n::shaping()).align_x(i18n::align_x()).into()
    }

    fn footer<'a>(&self, primary: &'a str, msg: Option<Message>, danger: bool) -> Element<'a, Message> {
        let p = self.palette;
        let mut primary_btn = button(text(tr(primary)).shaping(i18n::shaping()).size(12)).padding([6, 18]).on_press_maybe(msg);
        primary_btn = if danger {
            primary_btn.style(move |_t, status| button::Style {
                background: Some(Background::Color(if status == button::Status::Hovered {
                    Color { a: 0.88, ..p.danger }
                } else {
                    p.danger
                })),
                text_color: Color::WHITE,
                border: iced::border::rounded(3),
                ..Default::default()
            })
        } else {
            primary_btn.style(primary_button(p))
        };
        i18n::row(vec![
            horizontal_space().into(),
            button(text(tr("Cancel")).shaping(i18n::shaping()).size(12)).padding([6, 16]).on_press(Message::CloseDialog).style(secondary_button(p)).into(),
            primary_btn.into(),
        ])
        .spacing(8)
        .into()
    }

    fn dialog_add(&self) -> Element<'_, Message> {
        let p = self.palette;
        let a = &self.add;
        let url_ok = format::is_supported_link(&a.url);
        let category = FileCategory::from_filename(&a.filename);
        let dupe = url_ok && self.downloads.iter().any(|d| d.url == a.url.trim());

        let hint: Element<'_, Message> = if a.url.trim().is_empty() {
            text(tr("Paste an http(s) address or a magnet link.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted).into()
        } else if !url_ok {
            text(tr("That doesn't look like an http(s) or magnet link.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.danger).into()
        } else if dupe {
            text(tr("This address is already in your list. Adding it again creates a second copy.")).shaping(crate::ui::i18n::shaping())
                .size(10.5)
                .color(p.warning)
                .into()
        } else {
            row![icon(category.glyph(), 11.0, p.muted), text(format!("Category: {}", category.label())).size(10.5).color(p.muted)]
                .spacing(6)
                .into()
        };

        let mut body = column![
            i18n::row(vec![
                self.label("Address"),
                text_input("https://example.com/file.zip", &a.url)
                    .id(add_url_input_id())
                    .on_input(Message::AddUrlChanged)
                    .on_submit(Message::SubmitAdd)
                    .padding([6, 8])
                    .size(12)
                    .style(input_style(p))
                    .into(),
                button(text(tr("Paste")).shaping(i18n::shaping()).size(11.5)).padding([6, 10]).on_press(Message::PasteIntoAdd).style(secondary_button(p)).into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center),
            i18n::row(vec![self.label(""), hint]),
            i18n::row(vec![
                self.label("Save as"),
                text_input("Name from the address or server", &a.filename)
                    .on_input(Message::AddFilenameChanged)
                    .on_submit(Message::SubmitAdd)
                    .padding([6, 8])
                    .size(12)
                    .style(input_style(p))
                    .into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center),
            i18n::row(vec![
                self.label("Category"),
                pick_list(&FileCategory::ALL[..], Some(a.category.unwrap_or(category)), Message::AddCategoryPicked)
                    .text_size(11.5)
                    .padding([4, 8])
                    .into(),
                text(if a.category.is_some() { "chosen" } else { "detected from the name" }).size(10.5).color(p.muted).into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center),
            i18n::row(vec![
                self.label("Save to folder"),
                text_input("Folder", &a.folder)
                    .on_input(Message::AddFolderChanged)
                    .on_submit(Message::SubmitAdd)
                    .padding([6, 8])
                    .size(12)
                    .style(input_style(p))
                    .into(),
                pick_list(&self.prefs.recent_folders[..], None::<String>, Message::AddFolderChanged).placeholder("Recent").text_size(11.5).padding([4, 8]).into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center),
            i18n::row(vec![
                self.label("Mirrors"),
                text_input("optional: other addresses of the same file, separated by spaces", &a.mirrors)
                    .on_input(Message::AddMirrors)
                    .padding([6, 8])
                    .size(12)
                    .style(input_style(p))
                    .into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center),
            i18n::row(vec![
                self.label("From page"),
                text_input("optional: the web page the link came from (some sites need it)", &a.referer)
                    .on_input(Message::AddReferer)
                    .padding([6, 8])
                    .size(12)
                    .style(input_style(p))
                    .into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center),
            i18n::row(vec![
                self.label("Checksum"),
                text_input("optional: MD5, SHA-1 or SHA-256 to verify the file", &a.checksum)
                    .on_input(Message::AddChecksum)
                    .padding([6, 8])
                    .size(12)
                    .style(input_style(p))
                    .into(),
            ])
            .spacing(8)
            .align_y(Alignment::Center),
            i18n::row(vec![
                self.label(""),
                column![
                    i18n::check(tr("Put it in a category subfolder (e.g. …\\Video)"), a.category_subfolder, Message::AddCategorySubfolder, 13.0, 11.5),
                ]
                .spacing(6)
                .into(),
            ]),
        ]
        .spacing(8)
        .align_x(i18n::align_x());
        if let Some(err) = &a.error {
            body = body.push(i18n::row(vec![self.label(""), text(err).size(11.5).color(p.danger).into()]));
        }

        let footer = i18n::row(vec![
            horizontal_space().into(),
            button(text(tr("Cancel")).shaping(i18n::shaping()).size(12)).padding([6, 16]).on_press(Message::CloseDialog).style(secondary_button(p)).into(),
            button(text(tr("Download Later")).shaping(i18n::shaping()).size(12))
                .padding([6, 16])
                .on_press_maybe(url_ok.then_some(Message::AddLater))
                .style(secondary_button(p))
                .into(),
            button(text(tr("Start Download")).shaping(i18n::shaping()).size(12))
                .padding([6, 18])
                .on_press_maybe(url_ok.then_some(Message::SubmitAdd))
                .style(primary_button(p))
                .into(),
        ])
        .spacing(8);
        self.dialog_frame("Add New Download".into(), 600.0, body.into(), footer.into())
    }

    fn dialog_batch(&self) -> Element<'_, Message> {
        let p = self.palette;
        let links = format::extract_links(&self.batch.text());
        let body = column![
            text(tr("Paste links, one per line. Anything that isn't an http(s) or magnet link is skipped, and duplicates are merged.")).shaping(i18n::shaping())
                .size(11.5)
                .color(p.muted)
                .align_x(i18n::align_x()),
            text_editor(&self.batch)
                .placeholder("https://example.com/part1.zip\nhttps://example.com/part2.zip")
                .on_action(Message::BatchAction)
                .height(Length::Fixed(220.0))
                .size(11.5),
            i18n::row(vec![
                text(format!("{} link(s) found", links.len())).size(11.5).color(if links.is_empty() { p.muted } else { p.text }).into(),
                horizontal_space().into(),
                i18n::check(tr("Start downloading now"), self.batch_start_now, Message::BatchStartNow, 13.0, 11.5),
            ])
            .align_y(Alignment::Center),
            i18n::row(vec![
                text(tr("Name")).shaping(i18n::shaping()).size(11.5).width(Length::Fixed(48.0)).align_x(i18n::align_x()).into(),
                text_input("prefix", &self.batch_prefix).on_input(Message::BatchPrefix).padding([4, 8]).size(11.5).width(Length::Fixed(120.0)).style(input_style(p)).into(),
                text_input("suffix", &self.batch_suffix).on_input(Message::BatchSuffix).padding([4, 8]).size(11.5).width(Length::Fixed(120.0)).style(input_style(p)).into(),
                i18n::check(tr("Number 01, 02…"), self.batch_numbered, Message::BatchNumbered, 13.0, 11.5),
                i18n::check(tr("Keep the original name"), self.batch_keep_name, Message::BatchKeepName, 13.0, 11.5),
            ])
            .spacing(8)
            .align_y(Alignment::Center),
            text(match links.first().and_then(|l| format::batch_name(l, 1, links.len().to_string().len().max(2), &self.batch_prefix, &self.batch_suffix, self.batch_numbered, self.batch_keep_name)) {
                Some(n) => format!("First file: {}", n),
                None => "Names come from the addresses (or the server).".into(),
            })
            .size(10.5)
            .color(p.muted),
            text(format!("Files go to {}", self.settings.download_dir)).size(10.5).color(p.muted),
        ]
        .spacing(8)
        .align_x(i18n::align_x());
        let label: &'static str = if links.is_empty() { "Add Links" } else { "Add All" };
        self.dialog_frame(
            "Add Batch Download".into(),
            620.0,
            body.into(),
            self.footer(label, (!links.is_empty()).then_some(Message::SubmitBatch), false),
        )
    }

    fn dialog_options(&self) -> Element<'_, Message> {
        let p = self.palette;
        let o = &self.options;
        let tab = |label: &'static str, t: OptionsTab| {
            button(container(text(tr(label)).shaping(i18n::shaping()).size(12).align_x(i18n::align_x())).width(Length::Fill).align_x(i18n::align_x()))
                .width(Length::Fill)
                .padding([6, 12])
                .on_press(Message::SetOptionsTab(t))
                .style(flat_button(p, self.options_tab == t))
        };
        let field = |label: &'static str, value: &str, on: fn(String) -> Message, hint: String| {
            column![
                i18n::row(vec![
                    text(tr(label)).shaping(i18n::shaping()).size(11.5).color(p.muted).width(Length::Fixed(190.0)).align_x(i18n::align_x()).into(),
                    text_input("", value)
                        .on_input(on)
                        .on_submit(Message::SaveOptions)
                        .padding([5, 8])
                        .size(12)
                        .width(Length::Fixed(120.0))
                        .style(input_style(p))
                        .into(),
                ])
                .spacing(8)
                .align_y(Alignment::Center),
                i18n::row(vec![text("").width(Length::Fixed(198.0)).into(), text(hint).size(10.5).color(p.muted).align_x(i18n::align_x()).into()]),
            ]
            .spacing(2)
            .align_x(i18n::align_x())
        };

        let page: Element<'_, Message> = match self.options_tab {
            OptionsTab::General => column![
                text(tr("Default download folder")).shaping(i18n::shaping()).size(11.5).color(p.muted).align_x(i18n::align_x()),
                text_input("C:\\Users\\you\\Downloads", &o.download_dir)
                    .on_input(Message::OptDownloadDir)
                    .on_submit(Message::SaveOptions)
                    .padding([6, 8])
                    .size(12)
                    .style(input_style(p)),
                i18n::row(vec![
                    text(tr("If the file name exists")).shaping(i18n::shaping()).size(11.5).color(p.muted).width(Length::Fixed(150.0)).align_x(i18n::align_x()).into(),
                    pick_list(&crate::constants::FileExistsAction::ALL[..], Some(o.if_file_exists), Message::OptFileExists).text_size(12).into(),
                ])
                .spacing(8)
                .align_y(Alignment::Center),
                i18n::check(tr("Add the date to new file names"), o.add_date_to_names, Message::OptAddDate, 14.0, 12.0),
                i18n::check(tr("Sort new downloads into category subfolders by default"), o.category_subfolders, Message::OptCategorySubfolders, 13.0, 11.5),
                text(tr("Browser links (idr://) and batch downloads always use the default folder.")).shaping(i18n::shaping()).size(10.5).color(p.muted).align_x(i18n::align_x()),
                horizontal_rule(1),
                i18n::check(tr("Open the download window when a download starts"), o.show_progress_on_start, Message::OptShowProgress, 13.0, 11.5),
                i18n::check(tr("Show the file in Explorer when a download finishes"), o.open_folder_when_done, Message::OptOpenFolderDone, 13.0, 11.5),
                i18n::check(tr("Show the \"Download complete\" dialog"), o.show_complete_dialog, Message::OptShowComplete, 13.0, 11.5),
                i18n::check(tr("Watch the clipboard and offer to download copied links"), o.monitor_clipboard, Message::OptMonitorClipboard, 13.0, 11.5),
                i18n::check(tr("Ask before removing downloads"), o.confirm_remove, Message::OptConfirmRemove, 13.0, 11.5),
                i18n::check(tr("Keep running in the system tray when the window is closed"), o.close_to_tray, Message::OptCloseToTray, 14.0, 12.0),
                i18n::check(tr("Start minimized to the tray"), o.start_minimized, Message::OptStartMinimized, 14.0, 12.0),
                i18n::check(tr("Check for a newer version when the app starts"), o.check_updates, Message::OptCheckUpdates, 14.0, 12.0),
                i18n::check(tr("Start 1nternet Downloader when I sign in"), o.start_with_windows, Message::OptStartWithWindows, 13.0, 11.5),
            ]
            .spacing(8)
            .align_x(i18n::align_x())
            .into(),
            OptionsTab::Connection => column![
                field(
                    "Simultaneous downloads",
                    &o.max_concurrent,
                    Message::OptConcurrent,
                    format!("{}–{}", MIN_CONCURRENT_DOWNLOADS, MAX_CONCURRENT_DOWNLOADS)
                ),
                field(
                    "Connections per download",
                    &o.max_segments,
                    Message::OptSegments,
                    format!("{}–{}. Used only when the server accepts byte ranges.", MIN_SEGMENTS, MAX_SEGMENTS)
                ),
                field(
                    "Retries after an error",
                    &o.max_retries,
                    Message::OptRetries,
                    format!("{}–{}", MIN_RETRIES, MAX_RETRIES_LIMIT)
                ),
                i18n::row(vec![
                    text(tr("Speed mode")).shaping(i18n::shaping()).size(11.5).color(p.muted).width(Length::Fixed(190.0)).align_x(i18n::align_x()).into(),
                    pick_list(&crate::constants::SpeedMode::ALL[..], Some(o.speed_mode), Message::OptSpeedMode).text_size(12).into(),
                ])
                .spacing(8)
                .align_y(Alignment::Center),
                i18n::row(vec![
                    text(tr("User agent")).shaping(i18n::shaping()).size(11.5).color(p.muted).width(Length::Fixed(190.0)).align_x(i18n::align_x()).into(),
                    text_input("Built-in (browser-like)", &o.user_agent)
                        .on_input(Message::OptUserAgent)
                        .padding([4, 8])
                        .size(12)
                        .style(input_style(p))
                        .into(),
                ])
                .spacing(8)
                .align_y(Alignment::Center),
                field(
                    "Custom limit (KB/s)",
                    &o.speed_limit,
                    Message::OptSpeedLimit,
                    "Used when the speed mode is Custom. Applies to all downloads at once.".into()
                ),
                horizontal_rule(1),
                i18n::row(vec![
                    i18n::check(tr("Download quota: stop starting downloads after"), o.quota_enabled, Message::OptQuotaEnabled, 14.0, 12.0),
                    text_input("2048", &o.quota_mb).on_input(Message::OptQuotaMb).padding([3, 6]).size(12).width(Length::Fixed(70.0)).style(input_style(p)).into(),
                    text(tr("MB in")).shaping(i18n::shaping()).size(12).into(),
                    text_input("24", &o.quota_hours).on_input(Message::OptQuotaHours).padding([3, 6]).size(12).width(Length::Fixed(50.0)).style(input_style(p)).into(),
                    text(tr("hours")).shaping(i18n::shaping()).size(12).into(),
                ])
                .spacing(6)
                .align_y(Alignment::Center),
                horizontal_rule(1),
                text(tr("Connections per server (overrides the number above; * matches anything, e.g. *.example.com)")).shaping(i18n::shaping()).size(11).color(p.muted).align_x(i18n::align_x()),
                self.server_limits_list(),
                text(tr("Changes apply to downloads you add or restart from now on.")).shaping(i18n::shaping()).size(10.5).color(p.muted).align_x(i18n::align_x()),
            ]
            .spacing(8)
            .align_x(i18n::align_x())
            .into(),
            OptionsTab::Proxy => self.options_proxy_page(),
            OptionsTab::Logins => self.options_logins_page(),
            OptionsTab::Scheduler => self.options_scheduler_page(),
            OptionsTab::Rss => self.options_rss_page(),
            OptionsTab::WebUi => self.options_web_page(),
            OptionsTab::LinkRules => self.options_link_rules_page(),
            OptionsTab::Advanced => self.options_advanced_page(),
            OptionsTab::Files => self.options_files_page(),
            OptionsTab::Notifications => self.options_notifications_page(),
            OptionsTab::Torrent => self.options_torrent_page(),
            OptionsTab::Appearance => column![
                i18n::row(vec![
                    text(tr("Theme")).shaping(i18n::shaping()).size(11.5).color(p.muted).width(Length::Fixed(190.0)).align_x(i18n::align_x()).into(),
                    pick_list(&ThemeMode::ALL[..], Some(o.theme), Message::OptTheme).text_size(12).into(),
                ])
                .align_y(Alignment::Center),
                i18n::row(vec![
                    text(tr("Download progress colour")).shaping(i18n::shaping()).size(11.5).color(p.muted).width(Length::Fixed(190.0)).align_x(i18n::align_x()).into(),
                    pick_list(&Accent::ALL[..], Some(o.accent), Message::OptAccent).text_size(12).into(),
                ])
                .align_y(Alignment::Center),
                self.accent_swatches(o.accent, o.theme),
                text(tr("Column choice, sort order and pane visibility are under the View menu and are remembered automatically.")).shaping(i18n::shaping())
                    .size(10.5)
                    .color(p.muted)
                    .align_x(i18n::align_x()),
            ]
            .spacing(10)
            .align_x(i18n::align_x())
            .into(),
        };

        // Tabs rail on the start side (left in LTR, right in RTL).
        let tabs_col: Element<'_, Message> = column![
            tab("General", OptionsTab::General),
            tab("Connection", OptionsTab::Connection),
            tab("Proxy", OptionsTab::Proxy),
            tab("Site logins", OptionsTab::Logins),
            tab("Scheduler", OptionsTab::Scheduler),
            tab("RSS", OptionsTab::Rss),
            tab("Web interface", OptionsTab::WebUi),
            tab("Link grabber", OptionsTab::LinkRules),
            tab("Advanced", OptionsTab::Advanced),
            tab("Files", OptionsTab::Files),
            tab("Notifications", OptionsTab::Notifications),
            tab("Torrent", OptionsTab::Torrent),
            tab("Appearance", OptionsTab::Appearance),
        ]
        .spacing(2)
        .width(Length::Fixed(150.0))
        .into();
        let mut body = column![
            i18n::row(vec![
                tabs_col,
                vertical_rule(1).into(),
                container(scrollable(page)).height(Length::Fixed(440.0)).width(Length::Fill).padding([6, 4]).into(),
            ])
            .spacing(10),
        ]
        .spacing(6);
        if let Some(err) = &o.error {
            body = body.push(text(err).size(11.5).color(p.danger));
        }
        self.dialog_frame("Options".into(), 820.0, body.into(), self.footer("Save", Some(Message::SaveOptions), false))
    }

    fn options_proxy_page(&self) -> Element<'_, Message> {
        let p = self.palette;
        let o = &self.options;
        let manual = matches!(o.proxy_mode, crate::constants::ProxyMode::Http | crate::constants::ProxyMode::Socks5);
        let lbl = |s: &'static str| text(s).size(11.5).color(p.muted).width(Length::Fixed(120.0));
        let input = |ph: &'static str, v: &str, f: fn(String) -> Message, w: f32| {
            text_input(ph, v)
                .on_input_maybe(manual.then_some(f))
                .padding([4, 8])
                .size(12)
                .width(Length::Fixed(w))
                .style(input_style(p))
        };
        column![
            row![
                lbl("Proxy"),
                pick_list(&crate::constants::ProxyMode::ALL[..], Some(o.proxy_mode), Message::OptProxyMode).text_size(12),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![lbl("Address"), input("proxy.example.com", &o.proxy_host, Message::OptProxyHost, 260.0), text(tr("Port")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted), input("8080", &o.proxy_port, Message::OptProxyPort, 80.0)]
                .spacing(8)
                .align_y(Alignment::Center),
            row![lbl("User name"), input("optional", &o.proxy_user, Message::OptProxyUser, 200.0)]
                .spacing(8)
                .align_y(Alignment::Center),
            row![
                lbl("Password"),
                text_input("unchanged", &o.proxy_password)
                    .secure(true)
                    .on_input_maybe(manual.then_some(Message::OptProxyPassword))
                    .padding([4, 8])
                    .size(12)
                    .width(Length::Fixed(200.0))
                    .style(input_style(p)),
                text(tr("stored in the system keychain")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![lbl("Don't use it for"), input("localhost .lan 192.168.1.10", &o.proxy_bypass, Message::OptProxyBypass, 320.0)]
                .spacing(8)
                .align_y(Alignment::Center),
            text(tr("SOCKS5 also sends name lookups through the proxy. \"System settings\" uses the HTTP_PROXY, HTTPS_PROXY and NO_PROXY environment variables.")).shaping(crate::ui::i18n::shaping())
                .size(10.5)
                .color(p.muted),
            text(tr("Applies to downloads started after saving.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
        ]
        .spacing(8)
        .into()
    }

    fn server_limits_list(&self) -> Element<'_, Message> {
        let p = self.palette;
        let o = &self.options;
        let mut col = column![].spacing(4);
        for (i, (pat, max)) in o.server_limits.iter().enumerate() {
            col = col.push(
                row![
                    text(pat.clone()).size(12).width(Length::Fill),
                    text(format!("{} connection(s)", max)).size(12).color(p.muted),
                    button(text(tr("Remove")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::LimitRemove(i)).style(secondary_button(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        col.push(
            row![
                text_input("*.example.com", &o.limit_pattern).on_input(Message::LimitPattern).on_submit(Message::LimitAdd).padding([4, 8]).size(12).style(input_style(p)),
                text_input("2", &o.limit_max).on_input(Message::LimitMax).padding([4, 8]).size(12).width(Length::Fixed(50.0)).style(input_style(p)),
                button(text(tr("Add")).shaping(crate::ui::i18n::shaping()).size(12)).padding([4, 12]).on_press(Message::LimitAdd).style(secondary_button(p)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .into()
    }

    fn options_files_page(&self) -> Element<'_, Message> {
        let p = self.palette;
        let o = &self.options;
        let mut folders = column![text(tr("Save each category to its own folder (empty = the default folder)")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted)].spacing(5);
        for (i, (cat, folder)) in o.category_folders.iter().enumerate() {
            folders = folders.push(
                row![
                    text(*cat).size(12).width(Length::Fixed(110.0)),
                    text_input(&o.download_dir, folder)
                        .on_input(move |v| Message::OptCategoryFolder(i, v))
                        .padding([4, 8])
                        .size(12)
                        .style(input_style(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        column![
            folders,
            horizontal_rule(1),
            text(tr("When a download finishes")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
            checkbox(tr("Convert video streams (.m3u8) to .mp4 with FFmpeg when it's installed"), !o.keep_streams_as_ts).text_shaping(crate::ui::i18n::shaping())
                .on_toggle(|b| Message::OptKeepTs(!b))
                .size(14)
                .text_size(12),
            row![
                text(tr("Move the file to")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(110.0)),
                text_input("leave it where it was saved", &o.move_finished_to)
                    .on_input(Message::OptMoveFinishedTo)
                    .padding([4, 8])
                    .size(12)
                    .style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                text(tr("Remove it from the list after")).shaping(crate::ui::i18n::shaping()).size(12),
                text_input("0", &o.remove_after_days)
                    .on_input(Message::OptRemoveAfterDays)
                    .padding([4, 8])
                    .size(12)
                    .width(Length::Fixed(60.0))
                    .style(input_style(p)),
                text(tr("days (0 = never; the file is kept)")).shaping(crate::ui::i18n::shaping()).size(12).color(p.muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(10)
        .into()
    }

    fn options_notifications_page(&self) -> Element<'_, Message> {
        let p = self.palette;
        let o = &self.options;
        let snd = &o.sounds;
        let sound_row = |label: &'static str, k: u8, v: &str| {
            row![
                text(label).size(12).width(Length::Fixed(120.0)),
                text_input("system sound", v)
                    .on_input_maybe(snd.enabled.then_some(move |x| Message::OptSoundFile(k, x)))
                    .padding([4, 8])
                    .size(12)
                    .style(input_style(p)),
                button(text(tr("Play")).shaping(crate::ui::i18n::shaping()).size(11)).padding([3, 10]).on_press(Message::TestSound(k)).style(secondary_button(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        };
        let av = &o.antivirus;
        column![
            checkbox(tr("Play sounds"), snd.enabled).text_shaping(crate::ui::i18n::shaping()).on_toggle(Message::OptSoundsEnabled).size(14).text_size(12),
            sound_row("Download finished", 0, &snd.on_complete),
            sound_row("Download failed", 1, &snd.on_error),
            sound_row("All downloads done", 2, &snd.on_all_done),
            text(tr("Leave a box empty for the system's default sound; or type the path to a .wav file.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
            horizontal_rule(1),
            checkbox(tr("Scan each finished file for viruses"), av.enabled).text_shaping(crate::ui::i18n::shaping()).on_toggle(Message::OptAvEnabled).size(14).text_size(12),
            row![
                text(tr("Scanner")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(120.0)),
                text_input("path to the scanner program", &av.program)
                    .on_input_maybe(av.enabled.then_some(Message::OptAvProgram))
                    .padding([4, 8])
                    .size(12)
                    .style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                text(tr("Arguments")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(120.0)),
                text_input("\"%f\"", &av.arguments)
                    .on_input_maybe(av.enabled.then_some(Message::OptAvArgs))
                    .padding([4, 8])
                    .size(12)
                    .style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(tr("%f is replaced with the file's path. The default is Microsoft Defender on Windows.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
            horizontal_rule(1),
            text(tr("Run a program when a download finishes")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
            row![
                text(tr("Program")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(120.0)),
                text_input("none", &o.run_on_finish).on_input(Message::OptRunOnFinish).padding([4, 8]).size(12).style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                text(tr("Arguments")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(120.0)),
                text_input("\"%f\"", &o.run_on_finish_args).on_input(Message::OptRunOnFinishArgs).padding([4, 8]).size(12).style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(tr("%f = file path, %n = file name, %u = address. Also runs for finished torrents.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
        ]
        .spacing(10)
        .into()
    }

    fn speed_window_section(&self) -> Element<'_, Message> {
        let p = self.palette;
        let s = &self.options.scheduler;
        let on = s.speed_enabled;
        let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        let mut days = row![].spacing(10);
        for (i, n) in names.iter().enumerate() {
            let cb = checkbox(*n, s.speed_days[i]).size(14).text_size(12);
            days = days.push(if on { cb.on_toggle(move |b| Message::SchedSpeedDay(i, b)) } else { cb });
        }
        let time = |v: &str, f: fn(String) -> Message| {
            text_input("HH:MM", v).on_input_maybe(on.then_some(f)).padding([4, 8]).size(12).width(Length::Fixed(80.0)).style(input_style(p))
        };
        column![
            checkbox(tr("Use a different speed at set times"), on).text_shaping(crate::ui::i18n::shaping()).on_toggle(Message::SchedSpeedEnabled).size(14).text_size(12),
            row![
                text(tr("From")).shaping(crate::ui::i18n::shaping()).size(12),
                time(&s.speed_from, Message::SchedSpeedFrom),
                text(tr("to")).shaping(crate::ui::i18n::shaping()).size(12),
                time(&s.speed_to, Message::SchedSpeedTo),
                pick_list(&crate::constants::SpeedMode::ALL[..], Some(s.speed_mode), Message::SchedSpeedMode).text_size(12),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            days,
            text(tr("Outside these hours the normal speed mode applies. A window like 22:00–06:00 runs overnight.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
        ]
        .spacing(8)
        .into()
    }

    fn options_web_page(&self) -> Element<'_, Message> {
        let p = self.palette;
        let o = &self.options;
        let lbl = |t: &'static str| text(t).size(12).width(Length::Fixed(130.0));
        let running = WebUiServiceImpl::global().address();
        column![
            checkbox(tr("Control downloads from a web browser"), o.web_ui.enabled).text_shaping(crate::ui::i18n::shaping()).on_toggle(Message::WebEnabled).size(14).text_size(12),
            row![
                lbl("Port"),
                text_input("8780", &o.web_port).on_input(Message::WebPort).padding([4, 8]).size(12).width(Length::Fixed(90.0)).style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                lbl("User name"),
                text_input("admin", &o.web_ui.username).on_input(Message::WebUser).padding([4, 8]).size(12).width(Length::Fixed(200.0)).style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                lbl("Password"),
                text_input("leave empty to keep the saved one", &o.web_password)
                    .on_input(Message::WebPassword)
                    .secure(true)
                    .padding([4, 8])
                    .size(12)
                    .width(Length::Fixed(260.0))
                    .style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            checkbox(tr("Allow other devices on my network (phone, other computers)"), o.web_ui.allow_lan).text_shaping(crate::ui::i18n::shaping())
                .on_toggle(Message::WebAllowLan)
                .size(14)
                .text_size(12),
            text(tr("Off: only this computer can open it. On: anyone on your network who has the password can. Open it by IP address (for example http://192.168.1.20:8780). There is no HTTPS, so use it only on networks you trust.")).shaping(crate::ui::i18n::shaping())
                .size(10.5)
                .color(p.muted),
            row![
                text(match &running {
                    Some(a) => format!("Running at {}", a),
                    None => "Not running".to_string(),
                })
                .size(12),
                horizontal_space(),
                button(text(tr("Open in browser")).shaping(crate::ui::i18n::shaping()).size(11))
                    .padding([3, 10])
                    .on_press_maybe(running.is_some().then_some(Message::OpenWebUi))
                    .style(secondary_button(p)),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(10)
        .into()
    }

    fn options_rss_page(&self) -> Element<'_, Message> {
        let p = self.palette;
        let o = &self.options;
        let mut feeds = column![].spacing(4);
        if o.rss.feeds.is_empty() {
            feeds = feeds.push(text(tr("No feeds yet.")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted));
        }
        for (i, f) in o.rss.feeds.iter().enumerate() {
            let rule = match (f.must_contain.is_empty(), f.must_not_contain.is_empty()) {
                (true, true) => "every new item".to_string(),
                (false, true) => format!("titles with: {}", f.must_contain),
                (true, false) => format!("titles without: {}", f.must_not_contain),
                (false, false) => format!("with: {} · without: {}", f.must_contain, f.must_not_contain),
            };
            feeds = feeds.push(
                row![
                    column![text(f.url.clone()).size(12).wrapping(Wrapping::Glyph), text(rule).size(10.5).color(p.muted)].width(Length::Fill),
                    button(text(tr("Remove")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::RssRemove(i)).style(secondary_button(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        let inp = |ph: &'static str, v: &str, f: fn(String) -> Message| {
            text_input(ph, v).on_input(f).padding([4, 8]).size(12).style(input_style(p))
        };
        column![
            row![
                checkbox(tr("Check feeds every"), o.rss.enabled).text_shaping(crate::ui::i18n::shaping()).on_toggle(Message::RssEnabled).size(14).text_size(12),
                text_input("30", &o.rss_refresh).on_input(Message::RssRefresh).padding([3, 6]).size(12).width(Length::Fixed(60.0)).style(input_style(p)),
                text(tr("minutes")).shaping(crate::ui::i18n::shaping()).size(12),
                horizontal_space(),
                button(text(tr("Check now")).shaping(crate::ui::i18n::shaping()).size(11)).padding([3, 10]).on_press(Message::RssCheckNow).style(secondary_button(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            horizontal_rule(1),
            feeds,
            horizontal_rule(1),
            text(tr("Add a feed")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
            inp("https://example.com/feed.xml", &o.rss_new_url, Message::RssNewUrl),
            row![
                inp("title must contain (words)", &o.rss_new_contains, Message::RssNewContains),
                inp("…and not contain", &o.rss_new_not, Message::RssNewNot),
                button(text(tr("Add")).shaping(crate::ui::i18n::shaping()).size(12)).padding([4, 12]).on_press(Message::RssAdd).style(secondary_button(p)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            text(tr("Matching items (magnet, .torrent or file links) are added automatically. A feed without words only downloads items that appear after it was added. \"Check now\" uses the saved settings.")).shaping(crate::ui::i18n::shaping())
                .size(10.5)
                .color(p.muted),
        ]
        .spacing(8)
        .into()
    }

    fn options_scheduler_page(&self) -> Element<'_, Message> {
        let p = self.palette;
        let s = &self.options.scheduler;
        let on = s.enabled;
        let lbl = |t: &'static str| text(t).size(11.5).color(p.muted).width(Length::Fixed(150.0));
        let time = |ph: &'static str, v: &str, f: fn(String) -> Message| {
            text_input(ph, v).on_input_maybe(on.then_some(f)).padding([4, 8]).size(12).width(Length::Fixed(90.0)).style(input_style(p))
        };
        let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        let mut days = row![].spacing(10);
        for (i, n) in names.iter().enumerate() {
            let cb = checkbox(*n, s.days[i]).size(14).text_size(12);
            days = days.push(if on { cb.on_toggle(move |b| Message::SchedDay(i, b)) } else { cb });
        }
        column![
            checkbox(tr("Start and stop downloads on a schedule"), on).text_shaping(crate::ui::i18n::shaping()).on_toggle(Message::SchedEnabled).size(14).text_size(12),
            row![lbl("Start downloads at"), time("02:00", &s.start_at, Message::SchedStart), text(tr("24-hour, empty = don't start")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted)]
                .spacing(8)
                .align_y(Alignment::Center),
            row![lbl("Stop downloads at"), time("07:00", &s.stop_at, Message::SchedStop), text(tr("empty = don't stop")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted)]
                .spacing(8)
                .align_y(Alignment::Center),
            row![lbl("On these days"), days].spacing(8).align_y(Alignment::Center),
            row![
                lbl("When all are finished"),
                pick_list(&crate::constants::WhenDone::ALL[..], Some(s.when_done), Message::SchedWhenDone).text_size(12),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            horizontal_rule(1),
            self.speed_window_section(),
            text(tr("The start time resumes every paused or queued download. The finished action runs once, after a scheduled start, when nothing is downloading or waiting. Shut down waits 60 seconds (run \"shutdown /a\" to cancel on Windows).")).shaping(crate::ui::i18n::shaping())
                .size(10.5)
                .color(p.muted),
        ]
        .spacing(10)
        .into()
    }

    fn options_logins_page(&self) -> Element<'_, Message> {
        let p = self.palette;
        let o = &self.options;
        let mut list = column![row![
            text(tr("Site")).shaping(crate::ui::i18n::shaping()).size(11).color(p.muted).width(Length::FillPortion(3)),
            text(tr("User")).shaping(crate::ui::i18n::shaping()).size(11).color(p.muted).width(Length::FillPortion(2)),
            text("").width(Length::Fixed(70.0)),
        ]]
        .spacing(4);
        if o.logins.is_empty() {
            list = list.push(text(tr("No saved logins.")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted));
        }
        for (i, (site, user, pw)) in o.logins.iter().enumerate() {
            list = list.push(
                row![
                    text(site.clone()).size(12).width(Length::FillPortion(3)),
                    text(if pw.is_empty() { user.clone() } else { format!("{}  (new password)", user) })
                        .size(12)
                        .width(Length::FillPortion(2)),
                    button(text(tr("Remove")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::LoginRemove(i)).style(secondary_button(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        column![
            text(tr("User names and passwords for sites that ask you to sign in. The site also covers its subdomains.")).shaping(crate::ui::i18n::shaping())
                .size(11.5)
                .color(p.muted),
            list,
            horizontal_rule(1),
            row![
                text_input("files.example.com", &o.login_site).on_input(Message::LoginSite).padding([4, 8]).size(12).style(input_style(p)),
                text_input("user", &o.login_user).on_input(Message::LoginUser).padding([4, 8]).size(12).width(Length::Fixed(130.0)).style(input_style(p)),
                text_input("password", &o.login_pass)
                    .secure(true)
                    .on_input(Message::LoginPass)
                    .on_submit(Message::LoginAdd)
                    .padding([4, 8])
                    .size(12)
                    .width(Length::Fixed(130.0))
                    .style(input_style(p)),
                button(text(tr("Add")).shaping(crate::ui::i18n::shaping()).size(12)).padding([4, 12]).on_press(Message::LoginAdd).style(secondary_button(p)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            text(tr("Passwords are stored in the system keychain, never in settings files.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
        ]
        .spacing(8)
        .into()
    }

    /// Clickable colour chips; the chosen one is outlined.
    fn accent_swatches(&self, chosen: Accent, mode: ThemeMode) -> Element<'_, Message> {
        let p = self.palette;
        let dark = mode.resolve() == ThemeMode::Dark;
        let mut r = row![text("").width(Length::Fixed(190.0))].spacing(6);
        for c in Accent::ALL {
            let color = c.color(dark);
            let on = c == chosen;
            r = r.push(
                button(Space::new(Length::Fixed(22.0), Length::Fixed(22.0)))
                    .padding(0)
                    .on_press(Message::OptAccent(c))
                    .style(move |_t, _s| button::Style {
                        background: Some(Background::Color(color)),
                        border: Border { color: if on { p.text } else { p.border }, width: if on { 2.5 } else { 1.0 }, radius: 11.0.into() },
                        ..Default::default()
                    }),
            );
        }
        r.into()
    }

    fn dialog_delete<'a>(&'a self, ids: &'a [i64]) -> Element<'a, Message> {
        let p = self.palette;
        let names: Vec<&str> = ids.iter().filter_map(|id| self.find(*id)).map(|d| d.filename.as_str()).collect();
        let running = ids
            .iter()
            .filter_map(|id| self.find(*id))
            .filter(|d| d.status == DownloadStatus::Downloading)
            .count();
        let mut list = column![].spacing(2);
        for n in names.iter().take(6) {
            list = list.push(text(format!("•  {}", n)).size(11.5).wrapping(Wrapping::None));
        }
        if names.len() > 6 {
            list = list.push(text(format!("…and {} more", names.len() - 6)).size(11.5).color(p.muted));
        }
        let mut body = column![
            text(format!("Remove {} download(s) from the list?", ids.len())).size(13),
            list,
            checkbox(tr("Also delete the downloaded files from disk"), self.delete_with_file).text_shaping(crate::ui::i18n::shaping())
                .on_toggle(Message::DeleteWithFile)
                .size(13)
                .text_size(11.5),
            checkbox(tr("Don't ask me again (change it in Options)"), self.delete_dont_ask).text_shaping(crate::ui::i18n::shaping())
                .on_toggle(Message::DeleteDontAsk)
                .size(13)
                .text_size(11.5),
        ]
        .spacing(10);
        if running > 0 {
            body = body.push(text(format!("{} of them are still downloading and will be stopped.", running)).size(11.5).color(p.warning));
        }
        self.dialog_frame("Remove Downloads".into(), 480.0, body.into(), self.footer("Remove", Some(Message::ConfirmDelete), true))
    }

    fn dialog_properties(&self, id: i64) -> Element<'_, Message> {
        let p = self.palette;
        let Some(d) = self.find(id) else {
            return self.dialog_frame(
                "Download".into(),
                420.0,
                text(tr("This download is no longer in the list.")).shaping(crate::ui::i18n::shaping()).size(12).into(),
                row![horizontal_space(), button(text(tr("Close")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 16]).on_press(Message::CloseDialog).style(secondary_button(p))].into(),
            );
        };
        let meta = self.meta.get(&d.id);
        let category = FileCategory::from_filename(&d.filename);
        let dash = |v: String| if v.trim().is_empty() { "–".to_string() } else { v };
        // One label/value pair; labels share a fixed width so values line up.
        let kv = |k: &'static str, v: String| {
            row![
                text(k).size(11.5).color(p.muted).width(Length::Fixed(120.0)),
                text(dash(v)).size(12).wrapping(Wrapping::WordOrGlyph),
            ]
            .spacing(8)
        };

        // Header: file-type icon, name, address.
        let header = row![
            icon(category.glyph(), 26.0, p.accent),
            column![
                text(d.filename.clone()).size(14).wrapping(Wrapping::WordOrGlyph),
                text(d.url.clone()).size(11).color(p.muted).wrapping(Wrapping::Glyph),
            ]
            .spacing(2)
            .width(Length::Fill),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let resume = if d.segments.len() > 1 {
            "Yes".to_string()
        } else if d.total_bytes == 0 {
            "Unknown".to_string()
        } else {
            "Single connection".to_string()
        };
        let downloading = d.status == DownloadStatus::Downloading;
        let connections = d.segments.iter().filter(|s| s.is_active).count();

        // Status grid in two columns, like the classic progress window.
        let grid = row![
            column![
                kv("Status", status_label(d)),
                kv("Downloaded", format!("{} ({:.1}%)", format::bytes(d.downloaded_bytes), d.progress_percent)),
                kv("Transfer rate", if downloading { format::rate(d.speed_bytes_per_sec) } else { String::new() }),
            ]
            .spacing(5)
            .width(Length::FillPortion(1)),
            column![
                kv("File size", format::size(d.total_bytes)),
                kv("Time left", if downloading { format::eta(d.eta_seconds) } else { String::new() }),
                kv("Resume capability", resume),
            ]
            .spacing(5)
            .width(Length::FillPortion(1)),
        ]
        .spacing(16);

        // A single progress bar, with "x of y" on the right.
        let progress = row![
            container(crate::ui::view::big_progress(p, d)).width(Length::Fill),
            text(if d.total_bytes > 0 {
                format!("{} of {}", format::bytes(d.downloaded_bytes), format::bytes(d.total_bytes))
            } else {
                format::bytes(d.downloaded_bytes)
            })
            .size(11)
            .color(p.muted)
            .width(Length::Fixed(150.0)),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let details = self.prefs.progress_details;
        let mut col = column![header, horizontal_rule(1), grid, progress].spacing(12);
        if let Some(err) = &d.error_message {
            col = col.push(text(format!("Error: {}", err)).size(12).color(p.danger));
        }
        col = col.push(
            row![
                button(
                    row![
                        icon(if details { "\u{E70E}" } else { "\u{E70D}" }, 9.0, p.text),
                        text(if details { "Hide details" } else { "Show details" }).size(11.5),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([3, 8])
                .on_press(Message::ToggleProgressDetails)
                .style(flat_button(p, false)),
                horizontal_space(),
                text(if downloading && connections > 0 { format!("{} connection(s)", connections) } else { String::new() })
                    .size(11)
                    .color(p.muted),
            ]
            .align_y(Alignment::Center),
        );
        if details {
            let more = column![
                kv("Saved to", d.destination.clone()),
                kv("Type", category.label().to_string()),
                kv("Added", format::datetime(meta.map(|m| m.added_at))),
                kv("Last try", format::datetime(meta.and_then(|m| m.last_try_at))),
            ]
            .spacing(4);
            col = col
                .push(text(tr("Start positions and download progress by connections")).shaping(crate::ui::i18n::shaping()).size(11).color(p.muted))
                .push(self.segment_map(d))
                .push(scrollable(self.view_connections(d)).height(Length::Fixed(120.0)))
                .push(horizontal_rule(1))
                .push(more);
        }

        // Footer: transfer controls on the left, file actions on the right.
        let done = d.status == DownloadStatus::Completed;
        let toggle = match d.status {
            DownloadStatus::Downloading => button(text(tr("Pause")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 18]).on_press(Message::PauseOne(d.id)),
            DownloadStatus::Completed => button(text(tr("Resume")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 18]),
            _ => button(text(tr("Resume")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 18]).on_press(Message::ResumeOne(d.id)),
        }
        .style(primary_button(p));
        let footer = row![
            toggle,
            button(text(if done { "Remove" } else { "Cancel" }).size(12))
                .padding([6, 14])
                .on_press(Message::RemoveOne(d.id))
                .style(secondary_button(p)),
            horizontal_space(),
            button(text(tr("Open")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 12]).on_press_maybe(done.then_some(Message::OpenFile)).style(secondary_button(p)),
            button(text(tr("Open folder")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 12]).on_press(Message::OpenFolder).style(secondary_button(p)),
            button(text(tr("Copy address")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 12]).on_press(Message::CopyUrls).style(secondary_button(p)),
            button(text(tr("SHA-256")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 12]).on_press_maybe(done.then_some(Message::ShowSha256(d.id))).style(secondary_button(p)),
            button(text(tr("Close")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 14]).on_press(Message::CloseDialog).style(secondary_button(p)),
        ]
        .spacing(8);
        self.dialog_frame_icon(
            category.glyph(),
            format!("{:.0}%  {}", d.progress_percent, d.filename),
            680.0,
            col.into(),
            footer.into(),
        )
    }

    fn dialog_complete(&self, id: i64) -> Element<'_, Message> {
        let p = self.palette;
        let Some(d) = self.find(id) else {
            return self.dialog_about();
        };
        let field = |label: &'static str, value: String| {
            column![
                text(label).size(10.5).color(p.muted),
                container(text(value).size(11.5).wrapping(Wrapping::Glyph))
                    .padding([4, 8])
                    .width(Length::Fill)
                    .style(move |_t| container::Style {
                        background: Some(Background::Color(p.panel)),
                        text_color: Some(p.text),
                        border: Border { color: p.border, width: 1.0, radius: 3.0.into() },
                        ..Default::default()
                    }),
            ]
            .spacing(3)
        };
        let body = column![
            row![
                icon(FileCategory::from_filename(&d.filename).glyph(), 28.0, p.text),
                column![
                    text(d.filename.clone()).size(13),
                    text(format!("Downloaded {} ({} bytes).", format::size(d.total_bytes), d.total_bytes)).size(11.5).color(p.muted),
                ]
                .spacing(2),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            field("Address", d.url.clone()),
            field("The file was saved as", d.destination.clone()),
            checkbox(tr("Don't show this dialog again"), self.complete_dont_show).text_shaping(crate::ui::i18n::shaping())
                .on_toggle(Message::CompleteDontShow)
                .size(13)
                .text_size(11.5),
        ]
        .spacing(10);
        let footer = row![
            button(text(tr("Open")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 18]).on_press(Message::OpenFile).style(primary_button(p)),
            button(text(tr("Open folder")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 14]).on_press(Message::OpenFolder).style(secondary_button(p)),
            horizontal_space(),
            button(text(tr("Close")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 18]).on_press(Message::CloseDialog).style(secondary_button(p)),
        ]
        .spacing(8);
        self.dialog_frame_icon("", "Download complete".into(), 520.0, body.into(), footer.into())
    }

    fn dialog_category(&self, ids: &[crate::model::DownloadId]) -> Element<'_, Message> {
        let p = self.palette;
        let cats = self.queue_manager.torrent_settings().categories;
        let current = ids.first().and_then(|id| self.queue_manager.category_of(*id));
        let mut list = column![
            button(text(tr("No category")).shaping(crate::ui::i18n::shaping()).size(12)).width(Length::Fill).padding([4, 10]).on_press(Message::SetCategory(None)).style(flat_button(p, current.is_none())),
        ]
        .spacing(2);
        for c in &cats {
            let on = current.as_deref() == Some(c.name.as_str());
            list = list.push(
                row![
                    button(
                        column![
                            text(c.name.clone()).size(12),
                            text(if c.save_path.is_empty() { "default folder".to_string() } else { c.save_path.clone() }).size(10.5).color(p.muted),
                        ]
                        .spacing(1),
                    )
                    .width(Length::Fill)
                    .padding([4, 10])
                    .on_press(Message::SetCategory(Some(c.name.clone())))
                    .style(flat_button(p, on)),
                    button(text(tr("Delete")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::CatRemove(c.name.clone())).style(secondary_button(p)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }
        let body = column![
            text(format!("Pick a category for {} item(s). Click one to apply.", ids.len())).size(12).color(p.muted),
            scrollable(list).height(Length::Fixed(220.0)),
            checkbox(tr("Move a torrent's files to the category's folder"), self.cat_move).text_shaping(crate::ui::i18n::shaping()).on_toggle(Message::CatMove).size(14).text_size(12),
            horizontal_rule(1),
            text(tr("New category")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
            row![
                text_input("Name, e.g. Linux", &self.cat_name).on_input(Message::CatName).padding([5, 8]).size(12).width(Length::Fixed(160.0)).style(input_style(p)),
                text_input("Save folder (optional), e.g. D:\\Torrents\\Linux", &self.cat_folder).on_input(Message::CatFolder).padding([5, 8]).size(12).style(input_style(p)),
                button(text(tr("Add")).shaping(crate::ui::i18n::shaping()).size(12)).padding([5, 12]).on_press(Message::CatAdd).style(secondary_button(p)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(10);
        let footer = row![horizontal_space(), button(text(tr("Close")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 14]).on_press(Message::CloseDialog).style(secondary_button(p))];
        self.dialog_frame_icon("\u{E8B7}", "Category".into(), 560.0, body.into(), footer.into())
    }

    /// The Link Grabber tab of the main window.
    pub(super) fn link_grabber_panel(&self) -> Element<'_, Message> {
        use crate::constants::LinkState;
        let p = self.palette;
        let g = &self.link_grabber;
        let mut body = column![
            text(tr("Paste links (or use Import for .crawljob / link lists). Websites' Click'n'Load buttons also land here.")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
            text_editor(&g.input)
                .placeholder("https://example.com/file.part1.rar\nhttps://example.com/file.part2.rar")
                .on_action(Message::LgAction)
                .height(Length::Fixed(80.0))
                .size(11.5),
            row![
                button(text(if g.busy { "Checking…" } else { "Check links" }).size(12)).padding([5, 14]).on_press_maybe((!g.busy).then_some(Message::LgCheck)).style(primary_button(p)),
                button(text(tr("Import…")).shaping(crate::ui::i18n::shaping()).size(12)).padding([5, 12]).on_press(Message::LgImport).style(secondary_button(p)),
                button(text(tr("Clear")).shaping(crate::ui::i18n::shaping()).size(12)).padding([5, 12]).on_press(Message::LgClear).style(secondary_button(p)),
                horizontal_space(),
                text(format!("{} link(s)", g.rows.len())).size(11.5).color(p.muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8);
        if let Some(e) = &g.error {
            body = body.push(text(e.clone()).size(11.5).color(p.danger));
        }
        // Rows grouped by package.
        let mut packages: Vec<String> = Vec::new();
        for (l, _) in &g.rows {
            if !packages.contains(&l.package) {
                packages.push(l.package.clone());
            }
        }
        let mut list = column![].spacing(2);
        for pkg in &packages {
            let n = g.rows.iter().filter(|(l, _)| &l.package == pkg).count();
            list = list.push(row![icon("\u{E8B7}", 12.0, p.muted), text(format!("{}  ({} file(s))", pkg, n)).size(12)].spacing(6).align_y(Alignment::Center));
            for (i, (l, on)) in g.rows.iter().enumerate().filter(|(_, (l, _))| &l.package == pkg) {
                let (state, color) = match l.state {
                    LinkState::Online => ("online", p.accent),
                    LinkState::Offline => ("offline", p.danger),
                    LinkState::Unknown => ("not checked", p.muted),
                };
                list = list.push(
                    row![
                        Space::with_width(Length::Fixed(18.0)),
                        checkbox("", *on).on_toggle(move |b| Message::LgToggle(i, b)).size(14),
                        text(l.filename.clone()).size(11.5).width(Length::Fill).wrapping(Wrapping::Glyph),
                        text(l.size.map(format::bytes).unwrap_or_else(|| "–".into())).size(11.5).width(Length::Fixed(80.0)),
                        text(l.host.clone()).size(11).color(p.muted).width(Length::Fixed(130.0)),
                        text(state).size(11).color(color).width(Length::Fixed(70.0)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
                if !l.folder.is_empty() {
                    list = list.push(row![Space::with_width(Length::Fixed(40.0)), text(format!("rule folder: {}", l.folder)).size(10.5).color(p.muted)]);
                }
            }
        }
        body = body.push(horizontal_rule(1)).push(scrollable(list).height(Length::Fill)).push(
            row![
                text(tr("Save to")).shaping(crate::ui::i18n::shaping()).size(12),
                text_input("folder", &g.folder).on_input(Message::LgFolder).padding([4, 8]).size(12).style(input_style(p)),
                pick_list(&self.prefs.recent_folders[..], None::<String>, Message::LgFolder).placeholder("Recent").text_size(11.5).padding([3, 8]),
                text(tr("\\<package>")).shaping(crate::ui::i18n::shaping()).size(11).color(p.muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
        let picked = g.rows.iter().filter(|r| r.1).count();
        if let Some(at) = g.auto_confirm_at {
            let left = at.saturating_duration_since(std::time::Instant::now()).as_secs() + 1;
            body = body.push(
                row![
                    text(format!("Starting the ticked links in {} s", left)).size(11.5).color(p.muted),
                    button(text(tr("Cancel")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 10]).on_press(Message::LgCancelAutoConfirm).style(secondary_button(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        let footer = row![
            button(text(tr("Select all")).shaping(crate::ui::i18n::shaping()).size(11)).padding([4, 10]).on_press(Message::LgAll(true)).style(secondary_button(p)),
            button(text(tr("None")).shaping(crate::ui::i18n::shaping()).size(11)).padding([4, 10]).on_press(Message::LgAll(false)).style(secondary_button(p)),
            horizontal_space(),
            button(text(format!("Add {} (later)", picked)).size(12)).padding([6, 12]).on_press_maybe((picked > 0).then_some(Message::LgAdd(false))).style(secondary_button(p)),
            button(text(format!("Start {}", picked)).size(12)).padding([6, 14]).on_press_maybe((picked > 0).then_some(Message::LgAdd(true))).style(primary_button(p)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        container(column![body.height(Length::Fill), horizontal_rule(1), footer].spacing(8)).padding([10, 14]).height(Length::Fill).into()
    }

    /// Rename / Edit address: one text box.
    fn dialog_prompt(&self, kind: crate::ui::app::PromptKind) -> Element<'_, Message> {
        let p = self.palette;
        let (title, label) = match kind {
            crate::ui::app::PromptKind::Rename => ("Rename", "New file name"),
            crate::ui::app::PromptKind::EditAddress => ("Edit address", "New address (the same file from another link)"),
            crate::ui::app::PromptKind::Comment => ("Comment", "A note for this download (search finds it)"),
            crate::ui::app::PromptKind::ArchivePassword => ("Archive password", "None of the saved passwords opened this archive. Password:"),
            crate::ui::app::PromptKind::SpeedLimit => ("Speed limit", "KB/s for this download (0 = only the global limit)"),
            crate::ui::app::PromptKind::RemoteAddress => ("Another computer's 1IDM", "Its address (e.g. 192.168.1.20); its web interface must be on (Options › Web interface)"),
        };
        let body = column![
            text(label).size(12).color(p.muted),
            text_input("", &self.prompt_input).on_input(Message::PromptInput).on_submit(Message::PromptOk).padding([6, 8]).size(12.5).style(input_style(p)),
        ]
        .spacing(8);
        self.dialog_frame(title.into(), 520.0, body.into(), self.footer("OK", Some(Message::PromptOk), false))
    }

    fn dialog_text_view<'a>(&'a self, title: &'a str, body: &'a str) -> Element<'a, Message> {
        let p = self.palette;
        let content = scrollable(text(body).size(11.5).font(iced::Font::MONOSPACE).color(p.text)).height(Length::Fixed(380.0));
        self.dialog_frame(title.to_string(), 720.0, column![content].into(), self.footer("Close", Some(Message::CloseDialog), false))
    }

    fn dialog_confirm_exit(&self) -> Element<'_, Message> {
        let p = self.palette;
        let n = self.downloads.iter().filter(|d| d.status == crate::model::DownloadStatus::Downloading).count();
        let body = column![
            text(format!("{} file(s) are still downloading. They continue the next time you start the app if the server allows it.", n)).size(12.5),
            text(tr("Options › Advanced can turn this question off.")).shaping(crate::ui::i18n::shaping()).size(11).color(p.muted),
        ]
        .spacing(8);
        self.dialog_frame("Exit 1nternet Downloader?".into(), 460.0, body.into(), self.footer("Exit", Some(Message::ExitNow), false))
    }

    fn options_advanced_page(&self) -> Element<'_, Message> {
        let p = self.palette;
        let s = &self.settings;
        let small = |t: String| text(t).size(12);
        let num = |label: &'static str, value: String, hint: &'static str, on: fn(String) -> Message| {
            row![
                text(label).size(12).width(Length::Fixed(230.0)),
                text_input("0", &value).on_input(on).padding([4, 8]).size(12).width(Length::Fixed(80.0)).style(input_style(p)),
                text(hint).size(10.5).color(p.muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        };
        let toggle = |label: &'static str, on: bool, which: crate::ui::app::SettingToggle| {
            checkbox(label, on).on_toggle(move |v| Message::ToggleSetting(which, v)).size(14).text_size(12)
        };
        let rule_list = |rules: &[crate::config::ReplaceRule], remove: fn(usize) -> Message| {
            let mut c = column![].spacing(4);
            for (i, r) in rules.iter().enumerate() {
                c = c.push(
                    row![small(r.pattern.clone()).width(Length::Fixed(220.0)), small(format!("→ {}", r.replacement)).width(Length::Fill),
                        button(text(tr("Remove")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(remove(i)).style(secondary_button(p))]
                    .spacing(8)
                    .align_y(Alignment::Center),
                );
            }
            c
        };
        let mut skips = column![].spacing(4);
        for (i, sk) in s.extraction.skip_patterns.iter().enumerate() {
            skips = skips.push(row![small(sk.clone()).width(Length::Fill), button(text(tr("Remove")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::SkipRemove(i)).style(secondary_button(p))].spacing(8).align_y(Alignment::Center));
        }
        let ff = crate::services::ffmpeg_program(&s.ffmpeg_path);
        use crate::ui::app::{NumberSetting as N, SettingToggle as T};
        let numb = |label: &'static str, value: u32, hint: &'static str, which: N| {
            row![
                text(label).size(12).width(Length::Fixed(230.0)),
                text_input("0", &value.to_string()).on_input(move |v| Message::SetNumber(which, v)).padding([4, 8]).size(12).width(Length::Fixed(80.0)).style(input_style(p)),
                text(hint).size(10.5).color(p.muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        };
        let battery = crate::services::PlatformServiceTrait::battery(&crate::services::PlatformServiceImpl);
        column![
            text(tr("Notifications")).shaping(crate::ui::i18n::shaping()).size(12.5),
            toggle("When a download is added", s.notify_added, T::NotifyAdded),
            toggle("When a download finishes", s.notify_finished, T::NotifyFinished),
            toggle("When a download fails", s.notify_failed, T::NotifyFailed),
            horizontal_rule(1),
            text(tr("Power and safety")).shaping(crate::ui::i18n::shaping()).size(12.5),
            numb("Don't start downloads on battery below", s.min_battery_percent, "% (0 = no limit)", N::MinBattery),
            text(match battery { Some((pct, on)) => format!("Battery now: {}%{}", pct, if on { ", not charging" } else { ", plugged in" }), None => "No battery found".into() }).size(10.5).color(p.muted),
            toggle("Ask before quitting while files are downloading", s.confirm_exit_downloading, T::ConfirmExit),
            row![
                numb("Back up the download list every", s.backup_minutes, "minutes (0 = never; 5 kept)", N::BackupMinutes),
                button(text(tr("Back up now")).shaping(crate::ui::i18n::shaping()).size(11)).padding([3, 10]).on_press(Message::BackupNow).style(secondary_button(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            horizontal_rule(1),
            text(tr("Connection")).shaping(crate::ui::i18n::shaping()).size(12.5),
            row![
                text(tr("Proxy script (PAC)")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(230.0)),
                text_input("http://wpad/proxy.pac, or auto", &s.proxy.pac_url).on_input(Message::SetPacUrl).padding([4, 8]).size(12).style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(tr("The script picks a proxy for each download (Windows); site rules come first.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
            numb("Wait for a server to answer", s.connect_timeout_secs, "seconds", N::ConnectTimeout),
            numb("Give up when no data arrives for", s.read_timeout_secs, "seconds", N::ReadTimeout),
            row![
                text(tr("Internet protocol")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(230.0)),
                pick_list(&crate::constants::IpVersion::ALL[..], Some(s.ip_version), Message::SetIpVersion).text_size(12),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            horizontal_rule(1),
            text(tr("Video sites")).shaping(crate::ui::i18n::shaping()).size(12.5),
            row![
                text(tr("Save as")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(230.0)),
                pick_list(&crate::constants::VideoFormat::ALL[..], Some(s.video_format), Message::SetVideoFormat).text_size(12),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            numb("Highest resolution", s.video_max_height, "pixels high, e.g. 1080 (0 = best)", N::VideoMaxHeight),
            numb("Convert to MP3 at", s.mp3_bitrate_kbps, "kbit/s", N::Mp3Bitrate),
            row![
                text(tr("Subtitles (languages)")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(230.0)),
                text_input("en,hi (empty = none)", &s.video_subtitles).on_input(Message::SetSubtitles).padding([4, 8]).size(12).style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            horizontal_rule(1),
            text(tr("More downloads, reconnect, silent mode")).shaping(crate::ui::i18n::shaping()).size(12.5),
            numb("Start more downloads while the total is below", s.extra_when_below_kbps, "KB/s (0 = off)", N::ExtraBelowKbps),
            numb("… at most this many more", s.extra_downloads, "", N::ExtraDownloads),
            toggle("Reconnect (new IP) when a server says \"too many requests\", then retry", s.auto_reconnect, T::AutoReconnect),
            toggle("Silent mode while the window is hidden in the tray", s.silent_when_hidden, T::SilentWhenHidden),
            toggle("Ask for the password when no saved one opens an archive", s.ask_archive_password, T::AskArchivePassword),
            text(tr("Link filter: start a pattern with ! to always keep matching links (an exception).")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
            horizontal_rule(1),
            toggle("Link grabber: one package per site", s.link_grabber.split_by_host, T::SplitByHost),
            toggle("Link grabber: save archive passwords found in pasted text (\"Password: …\")", !s.link_grabber.skip_password_search, T::SearchPasswords),
            row![
                text(tr("Extraction: if a file exists")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(230.0)),
                pick_list(&crate::constants::ExtractExists::ALL[..], Some(s.extraction.if_exists), Message::SetExtractExists).text_size(12),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            toggle("Extract at low priority (keeps the computer responsive)", s.extraction.low_priority, T::ExtractLowPriority),
            checkbox(tr("No extra folder when the archive holds a single file or folder"), s.extraction.flatten_single).on_toggle(|v| Message::ToggleExtract(0, v)).size(14).text_size(12).text_shaping(crate::ui::i18n::shaping()),
            checkbox(tr("Deleted archives go to the Recycle Bin"), s.extraction.to_recycle_bin).on_toggle(|v| Message::ToggleExtract(1, v)).size(14).text_size(12).text_shaping(crate::ui::i18n::shaping()),
            row![
                text(tr("Extraction folder name")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(230.0)),
                text_input("{package}  ({archive}, {date})", &s.extraction.sub_path).on_input(Message::SetSubPath).padding([4, 8]).size(12).style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(tr("Archives inside archives to leave packed (e.g. *.exe.zip)")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
            {
                let mut c = column![].spacing(4);
                for (i, sk) in s.extraction.deep_skip_patterns.iter().enumerate() {
                    c = c.push(row![small(sk.clone()).width(Length::Fill), button(text(tr("Remove")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::DeepSkipRemove(i)).style(secondary_button(p))].spacing(8).align_y(Alignment::Center));
                }
                c
            },
            row![
                text_input("*.exe.zip", &self.deep_skip_input).on_input(Message::DeepSkipInput).on_submit(Message::DeepSkipAdd).padding([4, 8]).size(12).style(input_style(p)),
                button(text(tr("Add")).shaping(crate::ui::i18n::shaping()).size(12)).padding([4, 12]).on_press(Message::DeepSkipAdd).style(secondary_button(p)),
            ]
            .spacing(6),
            text(tr("Folders can use %server%, %date%, %year%, %month%, %day% and %content_type%.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
            horizontal_rule(1),
            text(tr("Site rules (own user agent and proxy per site)")).shaping(crate::ui::i18n::shaping()).size(12.5),
            {
                let mut c = column![].spacing(4);
                for (i, r) in s.site_rules.iter().enumerate() {
                    c = c.push(row![small(r.pattern.clone()).width(Length::Fixed(160.0)), small(format!("agent: {}  proxy: {}", if r.user_agent.is_empty() { "normal" } else { &r.user_agent }, if r.proxy.is_empty() { "normal" } else { &r.proxy })).width(Length::Fill),
                        button(text(tr("Remove")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::SiteRuleRemove(i)).style(secondary_button(p))].spacing(8).align_y(Alignment::Center));
                }
                c
            },
            row![
                text_input("*.example.com", &self.site_from).on_input(Message::SiteFrom).padding([4, 8]).size(12).width(Length::Fixed(150.0)).style(input_style(p)),
                text_input("user agent (optional)", &self.site_ua).on_input(Message::SiteUa).padding([4, 8]).size(12).style(input_style(p)),
                text_input("proxy: socks5://h:1080, direct", &self.site_proxy).on_input(Message::SiteProxy).padding([4, 8]).size(12).width(Length::Fixed(190.0)).style(input_style(p)),
                text_input("cookies (sign-in)", &self.site_cookies).on_input(Message::SiteCookies).padding([4, 8]).size(12).width(Length::Fixed(130.0)).style(input_style(p)),
                button(text(tr("Add")).shaping(crate::ui::i18n::shaping()).size(12)).padding([4, 12]).on_press(Message::SiteRuleAdd).style(secondary_button(p)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            horizontal_rule(1),
            text(tr("Crawler rules (Link Grabber)")).shaping(crate::ui::i18n::shaping()).size(12.5),
            {
                let mut c = column![].spacing(4);
                for (i, r) in s.link_grabber.crawler_rules.iter().enumerate() {
                    c = c.push(row![small(r.pattern.clone()).width(Length::Fixed(220.0)), small(format!("{}{}", r.action, if r.file_types.is_empty() { String::new() } else { format!(" ({})", r.file_types) })).width(Length::Fill),
                        button(text(tr("Remove")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::CrawlRuleRemove(i)).style(secondary_button(p))].spacing(8).align_y(Alignment::Center));
                }
                c
            },
            row![
                text_input("https://site.example/album/*", &self.crawl_from).on_input(Message::CrawlFrom).padding([4, 8]).size(12).style(input_style(p)),
                pick_list(&crate::constants::CrawlAction::ALL[..], Some(self.crawl_action), Message::CrawlActionPicked).text_size(11.5),
                text_input("types: zip mp4", &self.crawl_types).on_input(Message::CrawlTypes).padding([4, 8]).size(12).width(Length::Fixed(110.0)).style(input_style(p)),
                button(text(tr("Add")).shaping(crate::ui::i18n::shaping()).size(12)).padding([4, 12]).on_press(Message::CrawlRuleAdd).style(secondary_button(p)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            horizontal_rule(1),
            text(tr("Site grabber projects (scanned again, new files added)")).shaping(crate::ui::i18n::shaping()).size(12.5),
            {
                let mut c = column![].spacing(4);
                for (i, pr) in s.grabber_projects.iter().enumerate() {
                    c = c.push(row![small(format!("{}  (depth {}, every {} h)", pr.url, pr.depth, pr.every_hours)).width(Length::Fill),
                        button(text(tr("Remove")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::ProjectRemove(i)).style(secondary_button(p))].spacing(8).align_y(Alignment::Center));
                }
                if s.grabber_projects.is_empty() {
                    c = c.push(text(tr("None yet: Site grabber › Save as project.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted));
                }
                c
            },
            horizontal_rule(1),
            row![
                text(tr("Reconnect: type upnp as the reconnect command to use the router's UPnP.")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted).width(Length::Fill),
                button(text(tr("Find router")).shaping(crate::ui::i18n::shaping()).size(11)).padding([3, 10]).on_press(Message::FindRouter).style(secondary_button(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            horizontal_rule(1),
            text(tr("Keyboard shortcuts (Ctrl + letter)")).shaping(crate::ui::i18n::shaping()).size(12.5),
            {
                let mut c = column![].spacing(4);
                for (id, label, default) in crate::ui::app::SHORTCUT_ACTIONS {
                    let cur = self.prefs.shortcuts.get(id).cloned().unwrap_or_else(|| default.to_string());
                    c = c.push(row![text(label).size(12).width(Length::Fixed(230.0)), text(tr("Ctrl +")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
                        text_input("", &cur).on_input(move |v| Message::SetShortcut(id, v)).padding([3, 6]).size(12).width(Length::Fixed(44.0)).style(input_style(p))].spacing(8).align_y(Alignment::Center));
                }
                c
            },
            row![
                text(tr("Hide menu items")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(230.0)),
                text_input("labels, separated by commas", &self.prefs.hidden_menu_items.join(", ")).on_input(Message::SetHiddenMenu).padding([4, 8]).size(12).style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                text(tr("Language")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(230.0)),
                pick_list(
                    crate::ui::i18n::languages().iter().map(|c| crate::ui::i18n::display_name(c)).collect::<Vec<_>>(),
                    Some(crate::ui::i18n::display_name(&self.prefs.language)),
                    Message::SetLanguage,
                ).text_size(12),
                button(text(tr("Export language template")).shaping(crate::ui::i18n::shaping()).size(11)).padding([3, 10]).on_press(Message::ExportLanguageTemplate).style(secondary_button(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                text(tr("Row height")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(230.0)),
                text_input("22", &self.prefs.row_height.to_string()).on_input(Message::SetRowHeight).padding([4, 8]).size(12).width(Length::Fixed(80.0)).style(input_style(p)),
                text(tr("pixels (18–40)")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                text(tr("Look for updates every")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(230.0)),
                text_input("24", &self.prefs.update_every_hours.to_string()).on_input(Message::SetUpdateHours).padding([4, 8]).size(12).width(Length::Fixed(80.0)).style(input_style(p)),
                text(tr("hours while running (0 = only at start)")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            checkbox(tr("Show each site's icon next to its downloads"), self.prefs.show_site_icons).text_shaping(crate::ui::i18n::shaping()).on_toggle(|_| Message::ToggleSiteIcons).size(14).text_size(12),
            text(format!("Zoom {}% (View › Zoom, Ctrl + = / - / 0)", (self.prefs.ui_scale * 100.0).round())).size(10.5).color(p.muted),
            horizontal_rule(1),
            text(tr("Logs")).shaping(crate::ui::i18n::shaping()).size(12.5),
            numb("Delete log files older than", s.log_keep_days, "days", N::LogDays),
            toggle("Detailed logs (for problem reports; applies after a restart)", s.debug_log, T::DebugLog),
            horizontal_rule(1),
            text(tr("Downloads")).shaping(crate::ui::i18n::shaping()).size(12.5),
            num("Most downloads from one site at once", s.max_downloads_per_host.to_string(), "0 = no limit", Message::SetPerHost),
            num("Don't start when free disk space is below", s.min_free_space_mb.to_string(), "MB", Message::SetMinFree),
            toggle("Give finished files the date the server reports", s.keep_server_date, T::KeepServerDate),
            toggle("Resume unfinished downloads when the app starts", s.auto_start_on_launch, T::AutoStartOnLaunch),
            toggle("Remove downloads from the list when they finish (files stay)", s.remove_when_finished, T::RemoveWhenFinished),
            toggle("Silent mode: no windows or sounds when downloads start or finish", s.silent_mode, T::SilentMode),
            horizontal_rule(1),
            text(tr("Link grabber")).shaping(crate::ui::i18n::shaping()).size(12.5),
            num("Start checked links by themselves after", s.link_grabber.auto_confirm_seconds.to_string(), "seconds (0 = off)", Message::SetAutoConfirm),
            text(tr("Address rewrite: change links before they are checked (regular expressions).")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
            rule_list(&s.link_grabber.url_rewrite, Message::RewriteRemove),
            text(tr("File names: change names of new downloads (regular expressions).")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
            rule_list(&s.filename_rules, Message::NameRuleRemove),
            row![
                text_input("pattern, e.g. ^http://", &self.rule_from).on_input(Message::RuleFrom).padding([4, 8]).size(12).style(input_style(p)),
                text_input("replace with, e.g. https://", &self.rule_to).on_input(Message::RuleTo).padding([4, 8]).size(12).style(input_style(p)),
                button(text(tr("Add to addresses")).shaping(crate::ui::i18n::shaping()).size(11)).padding([4, 10]).on_press(Message::RewriteAdd).style(secondary_button(p)),
                button(text(tr("Add to file names")).shaping(crate::ui::i18n::shaping()).size(11)).padding([4, 10]).on_press(Message::NameRuleAdd).style(secondary_button(p)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            horizontal_rule(1),
            text(tr("Archives")).shaping(crate::ui::i18n::shaping()).size(12.5),
            toggle("Also extract archives found inside archives", s.extraction.deep, T::DeepExtraction),
            toggle("Delete .nfo / .sfv files of the package after extracting", s.extraction.delete_info_files, T::DeleteInfoFiles),
            text(tr("Leave these files out when extracting (e.g. *.txt)")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
            skips,
            row![
                text_input("*.url", &self.skip_input).on_input(Message::SkipInput).on_submit(Message::SkipAdd).padding([4, 8]).size(12).style(input_style(p)),
                button(text(tr("Add")).shaping(crate::ui::i18n::shaping()).size(12)).padding([4, 12]).on_press(Message::SkipAdd).style(secondary_button(p)),
            ]
            .spacing(6),
            row![
                text(tr("Extract into")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(90.0)),
                text_input("next to the archive", &s.extraction.custom_folder).on_input(Message::ExtractFolder).padding([4, 8]).size(12).style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            horizontal_rule(1),
            text(tr("FFmpeg (joins video and audio, converts streams)")).shaping(crate::ui::i18n::shaping()).size(12.5),
            row![
                text_input("found automatically", &s.ffmpeg_path).on_input(Message::SetFfmpegPath).padding([4, 8]).size(12).style(input_style(p)),
                button(text(tr("Get FFmpeg")).shaping(crate::ui::i18n::shaping()).size(11)).padding([4, 10]).on_press(Message::GetFfmpeg).style(secondary_button(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(if ff == "ffmpeg" { "Using ffmpeg from the system PATH (if installed)".to_string() } else { format!("Using {}", ff) }).size(10.5).color(p.muted),
            text(tr("Changes on this page are saved right away.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
        ]
        .spacing(10)
        .into()
    }

    fn options_link_rules_page(&self) -> Element<'_, Message> {
        let p = self.palette;
        let s = &self.settings;
        let small = |t: String| text(t).size(12);
        let mut rules = column![text(tr("Packagizer: files whose name matches go to that folder (first match wins).")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted)].spacing(4);
        for (i, r) in s.link_grabber.packagizer.iter().enumerate() {
            rules = rules.push(
                row![small(r.pattern.clone()).width(Length::Fixed(160.0)), small(format!("→ {}{}{}", r.folder, if r.host.is_empty() { String::new() } else { format!("  (only {})", r.host) }, if r.rename.is_empty() { String::new() } else { format!("  rename {}", r.rename) })).width(Length::Fill),
                    button(text(tr("Remove")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::RuleRemove(i)).style(secondary_button(p))]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        rules = rules.push(
            row![
                text_input("*.iso", &self.rule_pattern).on_input(Message::RulePattern).padding([4, 8]).size(12).width(Length::Fixed(160.0)).style(input_style(p)),
                text_input("D:\\ISOs", &self.rule_folder).on_input(Message::RuleFolder).on_submit(Message::RuleAdd).padding([4, 8]).size(12).style(input_style(p)),
                text_input("only site (optional)", &self.rule_host).on_input(Message::RuleHost).padding([4, 8]).size(12).width(Length::Fixed(130.0)).style(input_style(p)),
                text_input("rename {name}.{ext}", &self.rule_rename).on_input(Message::RuleRename).padding([4, 8]).size(12).width(Length::Fixed(140.0)).style(input_style(p)),
                button(text(tr("Add")).shaping(crate::ui::i18n::shaping()).size(12)).padding([4, 12]).on_press(Message::RuleAdd).style(secondary_button(p)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
        let mut filters = column![text(tr("Link filter: links matching these patterns are left out (e.g. */ads/*).")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted)].spacing(4);
        for (i, f) in s.link_grabber.link_filter.iter().enumerate() {
            filters = filters.push(row![small(f.clone()).width(Length::Fill), button(text(tr("Remove")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::FilterRemove(i)).style(secondary_button(p))].spacing(8).align_y(Alignment::Center));
        }
        filters = filters.push(
            row![
                text_input("*/ads/*", &self.filter_input).on_input(Message::FilterInput).on_submit(Message::FilterAdd).padding([4, 8]).size(12).style(input_style(p)),
                button(text(tr("Add")).shaping(crate::ui::i18n::shaping()).size(12)).padding([4, 12]).on_press(Message::FilterAdd).style(secondary_button(p)),
            ]
            .spacing(6),
        );
        let mut pws = column![].spacing(4);
        for (i, _) in s.extraction.passwords.iter().enumerate() {
            pws = pws.push(row![small(format!("Password {}  ••••••", i + 1)).width(Length::Fill), button(text(tr("Remove")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::PasswordRemove(i)).style(secondary_button(p))].spacing(8).align_y(Alignment::Center));
        }
        let seven = crate::services::ExtractServiceImpl::seven_zip(&s.extraction);
        column![
            rules,
            horizontal_rule(1),
            filters,
            horizontal_rule(1),
            text(tr("Archives")).shaping(crate::ui::i18n::shaping()).size(12.5),
            checkbox(tr("Extract archives when they finish (zip, rar, 7z, tar; multi-part too)"), s.extraction.enabled).text_shaping(crate::ui::i18n::shaping()).on_toggle(Message::ExtractEnabled).size(14).text_size(12),
            checkbox(tr("Into a folder named after the archive"), s.extraction.into_subfolder).text_shaping(crate::ui::i18n::shaping()).on_toggle(Message::ExtractSubfolder).size(14).text_size(12),
            checkbox(tr("Delete the archive (all parts) after extracting"), s.extraction.delete_after).text_shaping(crate::ui::i18n::shaping()).on_toggle(Message::ExtractDelete).size(14).text_size(12),
            row![
                text(tr("7-Zip")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(60.0)),
                text_input("found automatically", &s.extraction.seven_zip_path).on_input(Message::SevenZipPath).padding([4, 8]).size(12).style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(match seven { Some(p7) => format!("Using {}", p7.display()), None => "7-Zip not found: only .zip files can be extracted".into() }).size(10.5).color(p.muted),
            text(tr("Archive passwords (tried in order)")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
            pws,
            row![
                text_input("password", &self.password_input).on_input(Message::PasswordInput).on_submit(Message::PasswordAdd).secure(true).padding([4, 8]).size(12).style(input_style(p)),
                button(text(tr("Add")).shaping(crate::ui::i18n::shaping()).size(12)).padding([4, 12]).on_press(Message::PasswordAdd).style(secondary_button(p)),
            ]
            .spacing(6),
            horizontal_rule(1),
            text(tr("Video sites")).shaping(crate::ui::i18n::shaping()).size(12.5),
            row![
                text(match crate::services::VideoSiteServiceImpl::yt_dlp() {
                    Some(p) => format!("yt-dlp: {}", p.display()),
                    None => "yt-dlp isn't installed: YouTube, Vimeo, TikTok… pages and playlists need it".into(),
                })
                .size(11.5)
                .color(p.muted)
                .width(Length::Fill),
                button(text(tr("Get yt-dlp")).shaping(crate::ui::i18n::shaping()).size(11)).padding([3, 10]).on_press(Message::GetYtDlp).style(secondary_button(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            horizontal_rule(1),
            checkbox(tr("Click'n'Load: accept links from websites' download buttons (127.0.0.1:9666)"), s.click_n_load).text_shaping(crate::ui::i18n::shaping()).on_toggle(Message::ClickNLoad).size(14).text_size(12),
            checkbox(tr("Keep the computer awake while downloading"), s.prevent_sleep).text_shaping(crate::ui::i18n::shaping()).on_toggle(Message::PreventSleep).size(14).text_size(12),
            row![
                text(tr("Reconnect")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(80.0)),
                text_input("command that gets a new IP from your router", &s.reconnect_command).on_input(Message::ReconnectCommand).padding([4, 8]).size(12).style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(tr("Changes on this page are saved right away.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
        ]
        .spacing(10)
        .into()
    }

    fn dialog_grabber(&self) -> Element<'_, Message> {
        let p = self.palette;
        let g = &self.grabber;
        let depth_names = ["Only this page", "1 level of links", "2 levels", "3 levels"];
        let mut depth_row = row![text(tr("Follow links")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(100.0))].spacing(6).align_y(Alignment::Center);
        for (i, name) in depth_names.iter().enumerate() {
            depth_row = depth_row.push(
                button(text(*name).size(11)).padding([3, 8]).on_press(Message::GrabDepth(i as u32)).style(flat_button(p, g.depth == i as u32)),
            );
        }
        let mut body = column![
            row![
                text(tr("Start page")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(100.0)),
                text_input("https://example.com/downloads/", &g.url)
                    .on_input(Message::GrabUrl)
                    .on_submit(Message::RunGrab)
                    .padding([6, 8])
                    .size(12)
                    .style(input_style(p)),
                button(text(if g.busy { "Scanning…" } else { "Scan" }).size(12))
                    .padding([6, 14])
                    .on_press_maybe((!g.busy).then_some(Message::RunGrab))
                    .style(primary_button(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            depth_row,
            row![
                text(tr("File types")).shaping(crate::ui::i18n::shaping()).size(12).width(Length::Fixed(100.0)),
                text_input("zip pdf mp4", &g.extensions).on_input(Message::GrabExtensions).padding([5, 8]).size(12).style(input_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(tr("Pages on the same site are followed (up to 300 pages). Files may be on other servers.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
        ]
        .spacing(10);
        if let Some(e) = &g.error {
            body = body.push(text(e.clone()).size(11.5).color(p.danger));
        }
        let picked = g.found.iter().filter(|f| f.1).count();
        if g.scanned {
            body = body.push(horizontal_rule(1)).push(
                row![
                    text(format!("{} file(s) found, {} selected", g.found.len(), picked)).size(12),
                    horizontal_space(),
                    button(text(tr("Select all")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::GrabAll(true)).style(secondary_button(p)),
                    button(text(tr("Select none")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::GrabAll(false)).style(secondary_button(p)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
            let mut list = column![].spacing(2);
            for (i, (url, on)) in g.found.iter().enumerate().take(1000) {
                list = list.push(checkbox(url.clone(), *on).on_toggle(move |b| Message::GrabToggle(i, b)).size(14).text_size(11.5));
            }
            body = body.push(scrollable(list).height(Length::Fixed(300.0)));
        }
        let footer = row![
            horizontal_space(),
            button(text(format!("Download {} file(s)", picked)).size(12))
                .padding([6, 14])
                .on_press_maybe((picked > 0).then_some(Message::GrabDownload))
                .style(primary_button(p)),
            button(text(tr("Save as project (every 24 h)")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 12]).on_press_maybe((!g.url.trim().is_empty()).then_some(Message::GrabSaveProject)).style(secondary_button(p)),
            button(text(tr("Close")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 14]).on_press(Message::CloseDialog).style(secondary_button(p)),
        ]
        .spacing(8);
        self.dialog_frame_icon("\u{E774}", "Site grabber".into(), 760.0, body.into(), footer.into())
    }

    /// The Search tab of the main window: search box, category and plugin pickers, the
    /// plugin list (+ adds one) and the results.
    pub(super) fn search_panel(&self) -> Element<'_, Message> {
        use crate::constants::SearchCategory;
        let p = self.palette;
        let s = &self.tsearch;
        let disabled = self.queue_manager.torrent_settings().disabled_search_plugins;
        let plugins = crate::services::SearchServiceImpl.installed(&disabled);
        let mut choices: Vec<String> = vec!["Only enabled".into(), "All plugins".into()];
        choices.extend(plugins.iter().map(|p| p.name.clone()));
        let choice = if choices.contains(&s.plugin_choice) { s.plugin_choice.clone() } else { "Only enabled".into() };
        let bar = row![
            text_input("Search torrents", &s.query).on_input(Message::SearchQuery).on_submit(Message::RunSearch).padding([6, 8]).size(12).style(input_style(p)),
            pick_list(&SearchCategory::ALL[..], Some(s.category), Message::SearchCategoryPicked).text_size(12).padding([5, 8]),
            pick_list(choices, Some(choice), Message::SearchPluginPicked).text_size(12).padding([5, 8]),
            button(text(if s.busy { "Searching…" } else { "Search" }).size(12)).padding([6, 14]).on_press_maybe((!s.busy).then_some(Message::RunSearch)).style(primary_button(p)),
            button(text(tr("Search plugins…")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 12]).on_press(Message::SearchTogglePlugins).style(secondary_button(p)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let mut body = column![bar].spacing(10);

        for e in &s.errors {
            body = body.push(text(e.clone()).size(11.5).color(p.danger));
        }
        // Filters, like a torrent client's search: name text, minimum seeds, size range.
        let small = |ph: &'static str, v: &str, f: fn(String) -> Message, w: f32| {
            text_input(ph, v).on_input(f).padding([4, 6]).size(11.5).width(Length::Fixed(w)).style(input_style(p))
        };
        body = body.push(
            row![
                small("Filter search results…", &s.filter, Message::SearchFilter, 220.0),
                text(tr("Seeds ≥")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
                small("0", &s.min_seeds, Message::SearchMinSeeds, 50.0),
                text(tr("Size")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
                small("min MB", &s.min_mb, Message::SearchMinMb, 70.0),
                text(tr("to")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
                small("max MB", &s.max_mb, Message::SearchMaxMb, 70.0),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
        let needle = s.filter.trim().to_lowercase();
        let min_seeds: u32 = s.min_seeds.trim().parse().unwrap_or(0);
        let mb = |v: &str| v.trim().parse::<f64>().ok().map(|m| (m * 1_048_576.0) as u64);
        let (min_size, max_size) = (mb(&s.min_mb), mb(&s.max_mb));
        let shown: Vec<(usize, &crate::services::SearchResult)> = s
            .results
            .iter()
            .enumerate()
            .filter(|(_, r)| needle.is_empty() || r.title.to_lowercase().contains(&needle))
            .filter(|(_, r)| r.seeders >= min_seeds)
            .filter(|(_, r)| min_size.is_none_or(|m| r.size >= m) && max_size.is_none_or(|m| r.size == 0 || r.size <= m))
            .collect();
        let h = |t: &'static str, w: Length| text(t).size(11).color(p.muted).width(w);
        let mut rows = column![row![
            h("Name", Length::Fill),
            h("Size", Length::Fixed(80.0)),
            h("Seeders", Length::Fixed(56.0)),
            h("Leechers", Length::Fixed(56.0)),
            h("Engine", Length::Fixed(100.0)),
            h("Published", Length::Fixed(90.0)),
            h("", Length::Fixed(190.0)),
        ]
        .spacing(6)]
        .spacing(3);
        if s.searched && !s.busy {
            rows = rows.push(text(format!("Results (showing {} out of {})", shown.len(), s.results.len())).size(11).color(p.muted));
        }
        for (i, r) in shown.into_iter().take(500) {
            rows = rows.push(
                row![
                    text(r.title.clone()).size(11.5).wrapping(Wrapping::Glyph).width(Length::Fill),
                    text(if r.size == 0 { "–".into() } else { format::bytes(r.size) }).size(11.5).width(Length::Fixed(80.0)),
                    text(r.seeders.to_string()).size(11.5).width(Length::Fixed(56.0)),
                    text(r.leechers.to_string()).size(11.5).width(Length::Fixed(56.0)),
                    text(r.source.clone()).size(11).color(p.muted).width(Length::Fixed(100.0)),
                    text(r.published.clone()).size(11).color(p.muted).width(Length::Fixed(90.0)),
                    row![
                        button(text(tr("Download")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::SearchDownload(i)).style(secondary_button(p)),
                        button(text(tr("Page")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press_maybe(r.page.starts_with("http").then_some(Message::SearchOpenPage(i))).style(secondary_button(p)),
                        button(text(tr("Copy")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).on_press(Message::SearchCopyLink(i)).style(secondary_button(p)),
                    ]
                    .spacing(4)
                    .width(Length::Fixed(190.0)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }
        body = body.push(scrollable(rows).height(Length::Fill));
        let footer = row![text(tr("Only download what you have the right to.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted)].align_y(Alignment::Center);
        container(column![body.height(Length::Fill), horizontal_rule(1), footer].spacing(8)).padding([10, 14]).height(Length::Fill).into()
    }

    /// Search plugins window: the installed plugins as a table (name, version, url,
    /// enabled), settings for plugins that need them, and the actions along the bottom.
    fn dialog_search_plugins(&self) -> Element<'_, Message> {
        let p = self.palette;
        let disabled = self.queue_manager.torrent_settings().disabled_search_plugins;
        let plugins = crate::services::SearchServiceImpl.installed(&disabled);
        let h = |t: &'static str, w: Length| text(t).size(11).color(p.muted).width(w);
        let mut table = column![row![
            h("Name", Length::FillPortion(3)),
            h("Version", Length::Fixed(60.0)),
            h("Url", Length::FillPortion(4)),
            h("Enabled", Length::Fixed(60.0)),
            h("", Length::Fixed(80.0)),
        ]
        .spacing(8)]
        .spacing(4);
        if plugins.is_empty() {
            table = table.push(text(tr("No search plugins installed. Click Install a new one.")).shaping(crate::ui::i18n::shaping()).size(12).color(p.muted));
        }
        for pl in &plugins {
            let (id, id2) = (pl.id.clone(), pl.id.clone());
            table = table.push(
                row![
                    text(pl.name.clone()).size(12).width(Length::FillPortion(3)),
                    text(pl.version.clone()).size(12).width(Length::Fixed(60.0)),
                    text(pl.url.clone()).size(11.5).color(p.muted).wrapping(Wrapping::Glyph).width(Length::FillPortion(4)),
                    container(checkbox("", pl.enabled).on_toggle(move |b| Message::PluginEnabled(id.clone(), b)).size(14)).width(Length::Fixed(60.0)),
                    button(text(tr("Uninstall")).shaping(crate::ui::i18n::shaping()).size(11)).padding([2, 8]).width(Length::Fixed(80.0)).on_press(Message::PluginRemove(id2)).style(secondary_button(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
            // Values the plugin asks for (e.g. a server address and key).
            for (name, value) in &pl.settings {
                let (pid, pname) = (pl.id.clone(), name.clone());
                let secret = name.contains("key") || name.contains("token") || name.contains("password");
                table = table.push(
                    row![
                        Space::with_width(Length::Fixed(24.0)),
                        text(name.replace('_', " ")).size(11).color(p.muted).width(Length::Fixed(90.0)),
                        text_input(name, value)
                            .on_input(move |v| Message::PluginSetting(pid.clone(), pname.clone(), v))
                            .secure(secret)
                            .padding([3, 6])
                            .size(11.5)
                            .width(Length::Fixed(320.0))
                            .style(input_style(p)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            }
        }
        let mut body = column![
            text(tr("Installed search plugins:")).shaping(crate::ui::i18n::shaping()).size(12),
            container(scrollable(table).height(Length::Fixed(260.0))).padding(8).style(panel(p, p.sidebar)),
            text(tr("Search plugins are small files that tell the app how to search one site; they run inside the app. Only install plugins you trust, and only download what you have the right to.")).shaping(crate::ui::i18n::shaping()).size(10.5).color(p.muted),
        ]
        .spacing(8);
        for e in &self.tsearch.errors {
            body = body.push(text(e.clone()).size(11.5).color(p.danger));
        }
        let footer = row![
            button(text(tr("Install a new one")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 14]).on_press(Message::OpenAddPlugin).style(primary_button(p)),
            button(text(tr("Check for updates")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 14]).on_press(Message::PluginsCheckUpdates).style(secondary_button(p)),
            horizontal_space(),
            button(text(tr("Close")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 14]).on_press(Message::CloseDialog).style(secondary_button(p)),
        ]
        .spacing(8);
        self.dialog_frame_icon("\u{E721}", "Search plugins".into(), 720.0, body.into(), footer.into())
    }

    /// Plugin source window: install from a file on this computer or from a web link.
    fn dialog_add_search_plugin(&self) -> Element<'_, Message> {
        let p = self.palette;
        let s = &self.tsearch;
        let mut body = column![
            text(tr("Search plugin source:")).shaping(crate::ui::i18n::shaping()).size(12),
            row![
                button(text(tr("Local file")).shaping(crate::ui::i18n::shaping()).size(12)).padding([8, 22]).on_press(Message::PluginInstallFile).style(secondary_button(p)),
                button(text(tr("Web link")).shaping(crate::ui::i18n::shaping()).size(12)).padding([8, 22]).on_press(Message::PluginShowLink).style(secondary_button(p)),
            ]
            .spacing(10),
        ]
        .spacing(10);
        if s.show_link_input {
            body = body.push(text(tr("Plugin URL:")).shaping(crate::ui::i18n::shaping()).size(12)).push(
                row![
                    text_input("https://example.org/plugins/site.json", &s.plugin_url).on_input(Message::PluginUrl).on_submit(Message::PluginInstallUrl).padding([6, 8]).size(12).style(input_style(p)),
                    button(text(tr("OK")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 16]).on_press(Message::PluginInstallUrl).style(primary_button(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        if let Some(n) = &s.plugin_note {
            body = body.push(text(n.clone()).size(11.5).color(if n.starts_with("Not added") { p.danger } else { p.muted }));
        }
        let footer = row![horizontal_space(), button(text(tr("Cancel")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 14]).on_press(Message::SearchTogglePlugins).style(secondary_button(p))];
        self.dialog_frame_icon("\u{E710}", "Plugin source".into(), 460.0, body.into(), footer.into())
    }

    fn dialog_edit_tags(&self, ids: &[crate::model::DownloadId]) -> Element<'_, Message> {
        let p = self.palette;
        let mut known = row![].spacing(6);
        for (name, _) in self.queue_manager.tag_counts().into_iter().take(8) {
            let mut next = crate::model::TagItem::parse(&self.tags_input);
            let on = next.iter().any(|t| t.eq_ignore_ascii_case(&name));
            if on {
                next.retain(|t| !t.eq_ignore_ascii_case(&name));
            } else {
                next.push(name.clone());
            }
            known = known.push(
                button(text(name).size(11))
                    .padding([2, 8])
                    .on_press(Message::TagsInput(next.join(", ")))
                    .style(flat_button(p, on)),
            );
        }
        let body = column![
            text(format!("Tags for {} item(s), separated by commas. Leave empty to remove all tags.", ids.len())).size(12).color(p.muted),
            text_input("e.g. work, linux, movies", &self.tags_input)
                .on_input(Message::TagsInput)
                .on_submit(Message::SaveTags)
                .padding([6, 8])
                .size(12)
                .style(input_style(p)),
            known,
        ]
        .spacing(10);
        let footer = row![
            horizontal_space(),
            button(text(tr("Save")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 16]).on_press(Message::SaveTags).style(primary_button(p)),
            button(text(tr("Cancel")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 14]).on_press(Message::CloseDialog).style(secondary_button(p)),
        ]
        .spacing(8);
        self.dialog_frame_icon("\u{E8EC}", "Tags".into(), 420.0, body.into(), footer.into())
    }

    fn dialog_statistics(&self) -> Element<'_, Message> {
        use crate::services::{StatsServiceImpl, StatsServiceTrait};
        let p = self.palette;
        let st = StatsServiceImpl::global();
        let (mut t_down, mut t_up, mut t_count) = (0u64, 0u64, 0usize);
        for d in self.downloads.iter().filter(|d| d.is_torrent) {
            if let Some(x) = self.queue_manager.torrent_details(d.id) {
                t_down += x.extra.all_time_download;
                t_up += x.extra.all_time_upload;
                t_count += 1;
            }
        }
        let count = |s: crate::constants::DownloadStatus| self.downloads.iter().filter(|d| d.status == s).count();
        let kv = |k: &'static str, v: String| {
            row![text(k).size(12).color(p.muted).width(Length::Fixed(220.0)), text(v).size(12)].spacing(8)
        };
        let body = column![
            text(tr("This session")).shaping(crate::ui::i18n::shaping()).size(12.5),
            kv("Downloaded (web)", format::bytes(st.session_bytes())),
            kv("Downloads finished", st.session_completed().to_string()),
            horizontal_rule(1),
            text(tr("All time")).shaping(crate::ui::i18n::shaping()).size(12.5),
            kv("Downloaded (web)", format::bytes(st.all_time_bytes())),
            kv("Downloads finished", st.all_time_completed().to_string()),
            horizontal_rule(1),
            text(format!("Torrents in the list ({})", t_count)).size(12.5),
            kv("Downloaded", format::bytes(t_down)),
            kv("Uploaded", format::bytes(t_up)),
            kv("Share ratio", if t_down == 0 { "–".into() } else { format!("{:.2}", t_up as f64 / t_down as f64) }),
            horizontal_rule(1),
            text(tr("The list now")).shaping(crate::ui::i18n::shaping()).size(12.5),
            kv("Downloading / waiting", format!("{} / {}", count(crate::constants::DownloadStatus::Downloading), count(crate::constants::DownloadStatus::Queued))),
            kv("Paused / failed", format!("{} / {}", count(crate::constants::DownloadStatus::Paused), count(crate::constants::DownloadStatus::Error))),
            kv("Finished", count(crate::constants::DownloadStatus::Completed).to_string()),
        ]
        .spacing(5);
        let footer = row![horizontal_space(), button(text(tr("Close")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 16]).on_press(Message::CloseDialog).style(secondary_button(p))];
        self.dialog_frame_icon("\u{E9D2}", "Statistics".into(), 460.0, body.into(), footer.into())
    }

    fn dialog_about(&self) -> Element<'_, Message> {
        let p = self.palette;
        let keys = [
            ("Ctrl+N", "Add a download"),
            ("Ctrl+B", "Add a batch of links"),
            ("Ctrl+F", "Search"),
            ("Ctrl+A", "Select every visible row"),
            ("Ctrl / Shift + click", "Select several rows"),
            ("Double-click, Enter", "Properties"),
            ("Ctrl+R / Ctrl+P", "Resume / pause selected"),
            ("Del", "Remove selected"),
            ("Ctrl+O", "Options"),
            ("Esc", "Close a menu or dialog"),
        ];
        let mut table = column![].spacing(3);
        for (k, v) in keys {
            table = table.push(row![text(k).size(11.5).width(Length::Fixed(170.0)), text(v).size(11.5).color(p.muted)]);
        }
        let body = column![
            text(tr("1nternet Downloader")).shaping(crate::ui::i18n::shaping()).size(15),
            text(format!("Version {}", APP_VERSION)).size(11.5).color(p.muted),
            text(tr("Segmented HTTP(S) and BitTorrent download manager.")).shaping(crate::ui::i18n::shaping()).size(11.5),
            horizontal_rule(1),
            text(tr("Keyboard shortcuts")).shaping(crate::ui::i18n::shaping()).size(11.5).color(p.muted),
            table,
        ]
        .spacing(8);
        self.dialog_frame(
            "About".into(),
            460.0,
            body.into(),
            row![horizontal_space(), button(text(tr("Close")).shaping(crate::ui::i18n::shaping()).size(12)).padding([6, 18]).on_press(Message::CloseDialog).style(primary_button(p))].into(),
        )
    }
}
