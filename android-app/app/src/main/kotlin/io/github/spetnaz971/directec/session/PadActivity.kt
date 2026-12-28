// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.
package io.github.spetnaz971.directec.session

import android.app.Activity
import android.os.Bundle

class PadActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        sendBroadcast(UsbPads.answer(this))
        finish()
    }
}
