// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.NativeCore
import io.github.spetnaz971.directec.core.readAnswer
import io.github.spetnaz971.directec.data.TaskPriority
import io.github.spetnaz971.directec.data.TaskSource
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Those of this session: another process cannot open the task manager in it. */
class SessionTasks(private val core: Core) : TaskSource {
    override suspend fun list() = core.tasks()

    override suspend fun threads(id: Int) = core.threads(id)

    override suspend fun stack(id: Int, thread: Int) = core.stack(id, thread)

    override suspend fun end(id: Int) = core.endTask(id)

    override suspend fun setPriority(id: Int, priority: TaskPriority) = core.setPriority(id, priority)

    override suspend fun openWindowsManager() {
        withContext(Dispatchers.IO) { readAnswer(NativeCore.openTaskManager()) }
    }
}
