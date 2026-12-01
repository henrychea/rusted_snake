// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Henry Chea

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, FontWeight, MouseButton, ObjectFit, SharedString, Window, div, img,
    px,
};
use rusted_snake_core::{DeviceKind, DeviceSnapshot};

use crate::app::{Page, Root};
use crate::theme;
use crate::widgets::{self, OnPress};

/// Product image from OpenRazer when the daemon provides one, with the built-in
/// icon or mouse art as the base layer. A URL that cannot be loaded paints
/// nothing, so the fallback stays visible.
fn device_art(device: &DeviceSnapshot, size: f32) -> AnyElement {
    let mut stack = div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(10.))
        .bg(theme::accent_soft(0.06))
        .overflow_hidden();
    if device.kind == DeviceKind::Mouse {
        stack = stack.child(img("art/mouse.png").h(px(size * 0.86)));
    } else {
        stack = stack.child(widgets::icon(
            device.kind.icon(),
            size * 0.5,
            theme::accent(),
        ));
    }
    // GPUI fetches URI images only through an installed HttpClient, and this
    // app keeps the default NullHttpClient. The layer stays transparent when
    // the URL is missing, offline or unloadable, so the fallback painted
    // first remains visible.
    if !device.image_url.is_empty() {
        stack = stack.child(
            img(SharedString::from(device.image_url.clone()))
                .absolute()
                .inset_0()
                .size(px(size))
                .object_fit(ObjectFit::Contain),
        );
    }
    stack.into_any_element()
}

fn card_metric(label: &str, value: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .px(px(8.))
        .py(px(4.))
        .rounded(px(7.))
        .bg(theme::chrome())
        .border_1()
        .border_color(theme::border())
        .child(
            div()
                .text_size(px(9.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::dim())
                .child(label.to_string()),
        )
        .child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::text())
                .child(value.into()),
        )
}

impl Root {
    fn device_stats(&self, device: &DeviceSnapshot) -> impl IntoElement {
        let mut stats = div().flex().gap_2().flex_wrap();
        if let Some(dpi) = &device.dpi {
            stats = stats.child(widgets::stat(
                "DPI",
                format!("{} × {}", dpi.x, dpi.y),
                "Sensor speed",
            ));
        }
        if let Some(rate) = device.poll_rate {
            stats = stats.child(widgets::stat(
                "POLLING",
                format!("{rate} Hz"),
                "Report rate",
            ));
        }
        if let Some(brightness) = device.brightness {
            stats = stats.child(widgets::stat(
                "BRIGHTNESS",
                format!("{brightness:.0}%"),
                "Lighting level",
            ));
        }
        if let Some(battery) = &device.battery {
            stats = stats.child(widgets::stat(
                "BATTERY",
                format!("{:.0}%", battery.percent),
                if battery.charging {
                    "Charging"
                } else {
                    "On battery"
                },
            ));
        }
        stats
    }

    /// Per-device workspace header with back link, live device summary, and
    /// Synapse-style customization tabs (Buttons, Performance, Lighting).
    pub(crate) fn device_header(
        &self,
        device: &DeviceSnapshot,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut tabs = Self::device_tabs(device);
        if self.page.is_device_page() && !tabs.contains(&self.page) {
            tabs.push(self.page);
        }

        let mut tab_bar = div()
            .flex()
            .items_center()
            .gap_1()
            .p(px(4.))
            .rounded(px(11.))
            .bg(theme::chrome())
            .border_1()
            .border_color(theme::border())
            .w_full();

        for tab in tabs {
            let active = self.page == tab;
            let mut button = div()
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .h(px(36.))
                .px(px(16.))
                .rounded(px(8.))
                .cursor_pointer()
                .text_size(px(12.5))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(if active {
                    theme::text()
                } else {
                    theme::muted()
                })
                .bg(if active {
                    theme::surface_raised()
                } else {
                    gpui::transparent_black()
                })
                .hover(|style| {
                    style
                        .bg(theme::surface_raised())
                        .text_color(theme::text())
                })
                .on_press(cx.listener(move |this, _, _, cx| this.set_page(tab, cx)))
                .child(widgets::icon(
                    tab.icon(),
                    15.0,
                    if active {
                        theme::accent()
                    } else {
                        theme::muted()
                    },
                ))
                .child(tab.label());
            if active {
                button = button
                    .border_1()
                    .border_color(theme::accent_soft(0.32))
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left(px(12.))
                            .right(px(12.))
                            .h(px(2.))
                            .rounded_full()
                            .bg(theme::accent()),
                    );
            }
            tab_bar = tab_bar.child(button);
        }

        let has_stats = device.dpi.is_some()
            || device.poll_rate.is_some()
            || device.brightness.is_some()
            || device.battery.is_some();

        let mut summary_card = div()
            .flex()
            .flex_col()
            .gap_4()
            .p(px(18.))
            .w_full()
            .rounded(px(14.))
            .bg(theme::surface())
            .border_1()
            .border_color(theme::border())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .flex_wrap()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(device_art(device, 54.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .flex_wrap()
                                            .child(
                                                div()
                                                    .text_size(px(21.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme::text())
                                                    .child(device.display_name.clone()),
                                            )
                                            .child(widgets::pill("CONNECTED", theme::accent()))
                                            .child(widgets::pill(
                                                device.type_label(),
                                                theme::muted(),
                                            ))
                                            .children(device.onboard.as_ref().map(|_| {
                                                widgets::pill("ONBOARD MEMORY", theme::info())
                                            })),
                                    )
                                    .child(widgets::hint(format!(
                                        "Serial {} · Firmware {} · {:04x}:{:04x}",
                                        if device.serial.is_empty() {
                                            "unknown"
                                        } else {
                                            &device.serial
                                        },
                                        if device.firmware.is_empty() {
                                            "unknown"
                                        } else {
                                            &device.firmware
                                        },
                                        device.vid,
                                        device.pid,
                                    ))),
                            ),
                    ),
            );

        if has_stats {
            summary_card = summary_card.child(self.device_stats(device));
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .h(px(30.))
                            .px(px(10.))
                            .rounded(px(8.))
                            .bg(theme::surface())
                            .border_1()
                            .border_color(theme::border())
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::muted())
                            .cursor_pointer()
                            .hover(|style| {
                                style
                                    .bg(theme::surface_raised())
                                    .border_color(theme::border_strong())
                                    .text_color(theme::text())
                            })
                            .on_press(cx.listener(|this, _, _, cx| {
                                this.set_page(Page::Devices, cx);
                            }))
                            .child("← All Devices"),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme::dim())
                            .child(format!(
                                "OpenRazer {}",
                                if self.backend_info.version.is_empty() {
                                    "offline"
                                } else {
                                    &self.backend_info.version
                                }
                            )),
                    ),
            )
            .child(summary_card)
            .child(tab_bar)
    }

    pub(crate) fn devices_page(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut grid = div().flex().flex_wrap().gap_4().w_full();
        if self.devices.is_empty() {
            grid = grid.child(widgets::empty_state(
                "icons/usb.svg",
                "No Razer devices found",
                "Connect a Razer device and make sure openrazer-daemon is running. Your user must be in the plugdev or openrazer group.",
            ));
        }
        for item in self.devices.clone() {
            let id = item.id.clone();
            let tabs = Self::device_tabs(&item);

            let mut metrics = div().flex().items_center().gap_1p5().flex_wrap();
            if let Some(dpi) = &item.dpi {
                metrics = metrics.child(card_metric("DPI", format!("{}", dpi.x)));
            }
            if let Some(rate) = item.poll_rate {
                metrics = metrics.child(card_metric("POLL", format!("{rate} Hz")));
            }
            if let Some(brightness) = item.brightness {
                metrics = metrics.child(card_metric("LIGHT", format!("{brightness:.0}%")));
            }
            if let Some(battery) = &item.battery {
                metrics = metrics.child(card_metric(
                    "BAT",
                    format!(
                        "{:.0}%{}",
                        battery.percent,
                        if battery.charging { " ↑" } else { "" }
                    ),
                ));
            }
            if item.dpi.is_none()
                && item.poll_rate.is_none()
                && item.brightness.is_none()
                && item.battery.is_none()
            {
                metrics = metrics.child(card_metric(
                    "ZONES",
                    if item.zones.is_empty() {
                        "Ready".into()
                    } else {
                        format!("{}", item.zones.len())
                    },
                ));
            }

            let capability_summary = tabs
                .iter()
                .map(|tab| tab.label())
                .collect::<Vec<_>>()
                .join(" · ");

            let card = div()
                .flex()
                .flex_col()
                .gap_3()
                .w(px(284.))
                .p(px(16.))
                .rounded(px(14.))
                .bg(theme::surface())
                .border_1()
                .border_color(theme::border())
                .cursor_pointer()
                .hover(|style| {
                    style
                        .bg(theme::surface_raised())
                        .border_color(theme::accent_soft(0.45))
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.select_device(id.clone(), cx);
                    }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(device_art(&item, 48.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .gap_1()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .text_size(px(14.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::text())
                                        .child(item.display_name.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(widgets::pill(item.type_label(), theme::muted()))
                                        .children(item.onboard.as_ref().map(|_| {
                                            widgets::pill("ONBOARD", theme::info())
                                        })),
                                ),
                        ),
                )
                .child(metrics)
                .child(widgets::divider())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme::muted())
                                .child(capability_summary),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::accent())
                                .child("Customize")
                                .child(widgets::icon(
                                    "icons/chevron-right.svg",
                                    13.0,
                                    theme::accent(),
                                )),
                        ),
                );
            grid = grid.child(card);
        }

        let mut speaker = widgets::card_padded().flex_1().min_w(px(320.)).gap_4().child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(50.))
                                .rounded(px(12.))
                                .bg(theme::accent_soft(0.08))
                                .child(widgets::icon("icons/headset.svg", 24.0, theme::accent())),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(widgets::heading("Razer Leviathan V2 X"))
                                .child(widgets::hint(
                                    "Fix the hardware volume once, then use system volume.",
                                )),
                        ),
                )
                .child(
                    widgets::ghost_button("Refresh").on_press(cx.listener(|this, _, _, _| {
                        this.backend
                            .send(rusted_snake_backend::Command::RefreshLeviathanAudio);
                    })),
                ),
        );
        if let Some(error) = &self.leviathan_audio_error {
            speaker = speaker
                .child(widgets::pill("CHECK FAILED", theme::danger()))
                .child(widgets::hint(format!("Audio check failed: {error}")));
        } else if !self.leviathan_detected {
            speaker = speaker
                .child(widgets::pill("DISCONNECTED", theme::dim()))
                .child(widgets::hint(
                    "Connect the Razer Leviathan V2 X over USB to adjust its volume.",
                ));
        } else {
            let weak = cx.entity().downgrade();
            speaker = speaker.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(widgets::pill(
                        if self.leviathan_soft_volume_configured {
                            "VOLUME FIXED"
                        } else {
                            "NEEDS FIX"
                        },
                        if self.leviathan_soft_volume_configured {
                            theme::accent()
                        } else {
                            theme::warning()
                        },
                    ))
                    .child(
                        widgets::primary_button(if self.leviathan_soft_volume_configured {
                            "Fix volume again"
                        } else {
                            "Fix volume"
                        })
                        .on_press(move |_, _, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                this.backend
                                    .send(rusted_snake_backend::Command::ApplyLeviathanSoftVolume);
                                this.show_toast("Fixing Leviathan volume...".into(), false, cx);
                            });
                        }),
                    ),
            );
        }

        let openrgb_card = div()
            .flex()
            .flex_col()
            .justify_between()
            .gap_4()
            .w(px(284.))
            .p(px(22.))
            .rounded(px(14.))
            .bg(theme::surface())
            .border_1()
            .border_color(theme::border())
            .cursor_pointer()
            .hover(|style| {
                style
                    .bg(theme::surface_raised())
                    .border_color(theme::accent_soft(0.45))
            })
            .on_press(cx.listener(|this, _, _, cx| this.open_openrgb(cx)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(50.))
                            .rounded(px(12.))
                            .bg(theme::accent_soft(0.08))
                            .child(widgets::icon("icons/lighting.svg", 24.0, theme::accent())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(widgets::heading("OpenRGB"))
                            .child(widgets::hint(
                                "Control non-Razer RGB devices through the OpenRGB SDK.",
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(widgets::pill("LIGHTING", theme::muted()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::accent())
                            .child("Open")
                            .child(widgets::icon(
                                "icons/chevron-right.svg",
                                13.0,
                                theme::accent(),
                            )),
                    ),
            );

        div()
            .flex()
            .flex_col()
            .gap_5()
            .p(px(28.))
            .pb(px(44.))
            .max_w(px(1220.))
            .w_full()
            .child(self.page_header(
                "Devices",
                "Press a device card to customize its buttons, performance and lighting.",
                "icons/devices.svg",
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(widgets::section_label("OPENRAZER DEVICES"))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme::dim())
                            .child(format!(
                                "{} device{}",
                                self.devices.len(),
                                if self.devices.len() == 1 { "" } else { "s" }
                            )),
                    ),
            )
            .child(grid)
            .child(widgets::section_label("CUSTOM DEVICES"))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .w_full()
                    .child(speaker)
                    .child(openrgb_card),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .p(px(16.))
                    .rounded(px(12.))
                    .bg(theme::chrome())
                    .border_1()
                    .border_color(theme::border())
                    .child(widgets::icon("icons/info.svg", 16.0, theme::info()))
                    .child(widgets::hint(
                        "Rusted Snake speaks to devices through OpenRazer. Lighting and sensor changes are applied live; button changes use the mouse's own memory. Custom devices are built-in integrations that do not need OpenRazer.",
                    )),
            )
            .into_any_element()
    }
}
