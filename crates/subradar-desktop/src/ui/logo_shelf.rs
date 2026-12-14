use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Element, Length, Padding};
use subradar_core::catalog::services::CatalogRegistry;
use subradar_core::domain::ids::{IsoCurrencyCode, MinorUnitAmount};
use subradar_core::domain::subscription::ServiceCategory;
use subradar_core::fx::convert::format_minor_amount;

use crate::glass::uniforms::GlassElevation;
use crate::message::Message;
use crate::theme::palette::{with_alpha, GRAPHITE_950};
use crate::theme::presets::ResolvedTheme;
use crate::ui::gliding_capsule::{gliding_item_button_style, GlidingCapsuleGroup};
use crate::ui::{
    brand_icon_widget, font_medium, font_semibold, glass_card, glass_text_input_style,
    pill_button_style, segmented_well_style, slim_scrollable_style, slim_vertical_direction,
};

pub fn view_logo_shelf<'a>(
    theme: &ResolvedTheme,
    search_query: &'a str,
    selected_category: Option<ServiceCategory>,
    reduced_motion: bool,
) -> Element<'a, Message> {
    let ctrl_r = theme.control_radius();
    let well_r = theme.well_radius();
    let modal_r = theme.modal_radius();

    let header = row![
        column![
            text("Add Services")
                .size(theme.scale_font(18.0))
                .font(font_semibold())
                .color(theme.primary_ink),
            text("67 popular services with official icons and cancel links")
                .size(theme.scale_font(14.0))
                .color(theme.muted_ink),
        ]
        .spacing(3),
        Space::with_width(Length::Fill),
        button(
            text("Close")
                .size(theme.scale_font(14.0))
                .font(font_medium())
                .color(theme.primary_ink)
        )
        .padding([7, 14])
        .style(pill_button_style(
            theme.recessed_well,
            theme.primary_ink,
            ctrl_r
        ))
        .on_press(Message::ToggleLogoShelf),
    ]
    .align_y(Alignment::Center);

    let search_input = text_input(
        "Search services (Netflix, ChatGPT, GCash, Adobe...)",
        search_query,
    )
    .on_input(Message::LogoShelfSearchChanged)
    .size(theme.scale_font(15.0))
    .padding([8, 12])
    .style(glass_text_input_style(theme));

    let cats: [(Option<ServiceCategory>, &'static str); 8] = [
        (None, "All"),
        (Some(ServiceCategory::Streaming), "Streaming"),
        (Some(ServiceCategory::Ai), "AI"),
        (Some(ServiceCategory::Productivity), "Productivity"),
        (Some(ServiceCategory::Cloud), "Cloud"),
        (Some(ServiceCategory::Music), "Music"),
        (Some(ServiceCategory::Gaming), "Gaming"),
        (Some(ServiceCategory::Telecom), "Telecom"),
    ];

    let active_cat_idx = cats
        .iter()
        .position(|(cat_opt, _)| *cat_opt == selected_category)
        .unwrap_or(0);

    let mut cat_row = row![].spacing(4);
    for (cat_opt, label) in cats {
        let active = selected_category == cat_opt;
        let btn = button(
            text(label)
                .size(theme.scale_font(14.0))
                .font(font_medium())
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center),
        )
        .width(Length::Fill)
        .padding([6, 4])
        .style(gliding_item_button_style(
            if active {
                theme.accent_text()
            } else {
                theme.muted_ink
            },
            theme.primary_ink,
        ))
        .on_press(Message::LogoShelfCategorySelected(cat_opt));
        cat_row = cat_row.push(btn);
    }

    let cat_group = container(
        GlidingCapsuleGroup::new(cat_row, theme.capsule_style(ctrl_r))
            .active(Some(active_cat_idx))
            .capsule_radius(Some(ctrl_r))
            .reduced_motion(reduced_motion),
    )
    .width(Length::Fill)
    .padding(4)
    .style(segmented_well_style(theme, well_r));

    let q = search_query.trim().to_ascii_lowercase();
    let filtered: Vec<_> = CatalogRegistry::embedded_static()
        .services()
        .iter()
        .filter(|svc| {
            if let Some(cat) = selected_category {
                if svc.category != cat {
                    return false;
                }
            }
            if q.is_empty() {
                return true;
            }
            svc.name.to_ascii_lowercase().contains(&q)
                || svc.slug.to_ascii_lowercase().contains(&q)
                || svc
                    .aliases
                    .iter()
                    .any(|a| a.to_ascii_lowercase().contains(&q))
        })
        .collect();

    let card_h = (58.0 * theme.text_scale.factor()).ceil();
    let mut grid = column![].spacing(8);
    for chunk in filtered.chunks(3) {
        let mut r = row![].spacing(8);
        for svc in chunk {
            let plan = CatalogRegistry::primary_plan(svc);
            let price_label = IsoCurrencyCode::parse(&plan.default_currency)
                .ok()
                .and_then(|c| {
                    MinorUnitAmount::new(plan.default_price_minor)
                        .ok()
                        .map(|m| format_minor_amount(m, c))
                })
                .unwrap_or_else(|| plan.default_currency.clone());

            let card_btn = button(
                row![
                    brand_icon_widget(
                        Some(svc.slug.as_str()),
                        svc.brand_color.as_str(),
                        svc.monogram.as_str(),
                        26.0,
                        theme.spec.is_light,
                    ),
                    column![
                        text(svc.name.as_str())
                            .size(theme.scale_font(15.0))
                            .font(font_medium())
                            .color(theme.primary_ink),
                        text(price_label)
                            .size(theme.scale_font(13.0))
                            .color(theme.muted_ink),
                    ]
                    .spacing(2),
                    Space::with_width(Length::Fill),
                    text("+")
                        .size(theme.scale_font(16.0))
                        .font(font_semibold())
                        .color(theme.primary_ink),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(card_h))
            .padding([8, 12])
            .style(pill_button_style(
                theme.recessed_well,
                theme.primary_ink,
                well_r,
            ))
            .on_press(Message::AddFromCatalog(svc.slug.clone()));

            r = r.push(card_btn);
        }
        for _ in chunk.len()..3 {
            r = r.push(Space::with_width(Length::Fill));
        }
        grid = grid.push(r);
    }

    let scroll_h = 6.0 * card_h + 5.0 * 8.0 + 8.0;
    let modal = glass_card(
        theme,
        column![
            header,
            search_input,
            cat_group,
            scrollable(
                container(grid)
                    .padding(Padding {
                        top: 4.0,
                        right: 16.0,
                        bottom: 4.0,
                        left: 0.0,
                    })
                    .width(Length::Fill),
            )
            .direction(slim_vertical_direction())
            .style(slim_scrollable_style(theme))
            .height(Length::Fixed(scroll_h)),
        ]
        .spacing(12),
        20,
        modal_r,
        GlassElevation::FloatingModal,
        None,
    )
    .width(Length::Fixed(880.0));

    container(modal)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(|_| container::Style {
            background: Some(with_alpha(GRAPHITE_950, 0.92).into()),
            ..Default::default()
        })
        .into()
}
