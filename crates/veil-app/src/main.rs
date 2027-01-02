// SPDX-FileCopyrightText: 2026 The Veil contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    veil_app::run()
}
