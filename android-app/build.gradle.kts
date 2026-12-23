// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.compose) apply false
    alias(libs.plugins.serialization) apply false
}

// Lets the outputs live on another disk.
System.getenv("DIRECTEC_BUILD_DIR")?.let { root ->
    allprojects { layout.buildDirectory = file("$root/${project.name}") }
}
