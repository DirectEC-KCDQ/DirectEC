// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.
plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.compose) apply false
    alias(libs.plugins.serialization) apply false
}

System.getenv("DIRECTEC_BUILD_DIR")?.let { root ->
    allprojects { layout.buildDirectory = file("$root/${project.name}") }
}
