use iced::widget::{button, column, container, row, text, Space};
use iced::{Alignment, Element, Length};
use renewpane_core::net::updater::{SemVer, UpdateManifest};

use crate::glass::uniforms::{GlassCardUniforms, GlassElevation};
use crate::message::Message;
use crate::theme::palette::{CRIMSON, PAPER};
use crate::theme::presets::ResolvedTheme;
use crate::ui::{font_medium, font_semibold, glass_card, pill_button_style};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateUiState {
    Idle,
    Checking {
        manual: bool,
    },
    UpToDate {
        latest: SemVer,
    },
    Available {
        manifest: UpdateManifest,
        dismissed: bool,
    },
    Downloading {
        version: SemVer,
    },
    Applying {
        version: SemVer,
    },
    Failed {
        message: String,
        release_url: Option<String>,
        manual: bool,
    },
}

pub fn view_update_banner<'a>(
    theme: &ResolvedTheme,
    state: &'a UpdateUiState,
) -> Option<Element<'a, Message>> {
    let ctrl_r = theme.control_radius();
    let well_r = theme.well_radius();

    let (content, accent_override): (Element<'a, Message>, Option<([f32; 3], f32)>) = match state {
        UpdateUiState::Available {
            manifest,
            dismissed: false,
        } => {
            let row_ui = row![
                column![
                    text(format!(
                        "New version ready: Renewpane v{}",
                        manifest.version
                    ))
                    .size(theme.scale_font(15.0))
                    .font(font_semibold())
                    .color(theme.primary_ink),
                    text("Verified download with automatic restart.")
                        .size(theme.scale_font(13.0))
                        .color(theme.muted_ink),
                ]
                .spacing(2)
                .width(Length::Fill),
                button(
                    text("Later")
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .color(theme.primary_ink)
                )
                .height(Length::Fixed(38.0))
                .padding([7, 14])
                .style(pill_button_style(
                    theme.recessed_well,
                    theme.primary_ink,
                    ctrl_r
                ))
                .on_press(Message::DismissUpdateBanner),
                button(
                    text("Update & Restart")
                        .size(theme.scale_font(14.0))
                        .font(font_semibold())
                        .color(theme.primary_cta_text())
                )
                .height(Length::Fixed(38.0))
                .padding([7, 16])
                .style(theme.primary_cta_style(ctrl_r))
                .on_press(Message::StartUpdateDownload),
            ]
            .spacing(10)
            .align_y(Alignment::Center);
            (
                row_ui.into(),
                GlassCardUniforms::active_accent(theme.accent),
            )
        }
        UpdateUiState::Downloading { version } => {
            let row_ui = row![
                text(format!("Downloading and checking Renewpane v{version}..."))
                    .size(theme.scale_font(15.0))
                    .font(font_medium())
                    .color(theme.primary_ink),
                Space::with_width(Length::Fill),
                text("Please wait")
                    .size(theme.scale_font(13.0))
                    .color(theme.muted_ink),
            ]
            .align_y(Alignment::Center);
            (
                row_ui.into(),
                GlassCardUniforms::active_accent(theme.accent),
            )
        }
        UpdateUiState::Applying { version } => {
            let row_ui = row![text(format!(
                "Update checked. Restarting Renewpane v{version}..."
            ))
            .size(theme.scale_font(15.0))
            .font(font_semibold())
            .color(theme.primary_ink),]
            .align_y(Alignment::Center);
            (
                row_ui.into(),
                GlassCardUniforms::active_accent(theme.accent),
            )
        }
        UpdateUiState::Failed {
            message,
            release_url,
            manual: true,
        } => {
            let mut r = row![text(message)
                .size(theme.scale_font(14.0))
                .font(font_medium())
                .color(theme.primary_ink)
                .width(Length::Fill),]
            .spacing(10)
            .align_y(Alignment::Center);

            if let Some(url) = release_url {
                r = r.push(
                    button(
                        text("Open Download Page")
                            .size(theme.scale_font(14.0))
                            .font(font_medium())
                            .color(theme.primary_ink),
                    )
                    .height(Length::Fixed(38.0))
                    .padding([7, 14])
                    .style(pill_button_style(
                        theme.recessed_well,
                        theme.primary_ink,
                        ctrl_r,
                    ))
                    .on_press(Message::OpenCancelUrl(url.clone())),
                );
            }
            r = r.push(
                button(
                    text("Dismiss")
                        .size(theme.scale_font(14.0))
                        .font(font_medium())
                        .color(PAPER),
                )
                .height(Length::Fixed(38.0))
                .padding([7, 14])
                .style(pill_button_style(CRIMSON, PAPER, ctrl_r))
                .on_press(Message::DismissUpdateBanner),
            );
            (r.into(), Some(GlassCardUniforms::crimson_accent()))
        }
        _ => return None,
    };

    let banner = container(glass_card(
        theme,
        content,
        [10, 16],
        well_r,
        GlassElevation::Card,
        accent_override,
    ))
    .width(Length::Fill)
    .padding([8, 16]);

    Some(banner.into())
}
