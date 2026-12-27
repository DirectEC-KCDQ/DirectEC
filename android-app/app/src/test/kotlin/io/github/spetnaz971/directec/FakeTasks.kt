// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import io.github.spetnaz971.directec.core.Failure
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Task
import io.github.spetnaz971.directec.core.TaskActivity
import io.github.spetnaz971.directec.core.TaskFrame
import io.github.spetnaz971.directec.core.TaskStack
import io.github.spetnaz971.directec.core.TaskThread
import io.github.spetnaz971.directec.data.TaskPriority
import io.github.spetnaz971.directec.data.TaskSource

class FakeTasks : TaskSource {
    val done = mutableListOf<String>()
    var reads = 0
    var isRefusing = false
    var isUnreadable = false
    private var tasks = listOf(
        Task(4242, "DevilMayCry4SpecialEdition.exe", threads = 3, memory = 2_100L shl 20, swapped = 96L shl 20, cpuMs = 81_000, nice = 0),
        Task(4200, "services.exe", isSystem = true, threads = 9, memory = 9L shl 20, cpuMs = 300),
        Task(4190, "wineserver", isSystem = true, canEnd = false, threads = 1, memory = 14L shl 20, cpuMs = 5_200),
    )

    override suspend fun list(): List<Task> {
        reads++
        if (isUnreadable) throw CoreException(Failure("io", "refused"))
        return tasks
    }

    override suspend fun threads(id: Int) = listOf(
        TaskThread(id, "DevilMayCry4Spe", TaskActivity.Running, 60_000, -8),
        TaskThread(id + 1, "dxvk-submit", TaskActivity.Waiting, 14_000),
        TaskThread(id + 2, "dxvk-cs", TaskActivity.Blocked, 7_000),
    )

    override suspend fun stack(id: Int, thread: Int) =
        TaskStack(listOf(TaskFrame("ntdll.so", "5a3c8"), TaskFrame("d3d11.dll", "1b2040"), TaskFrame(offset = "1f40")), 18_432)

    override suspend fun end(id: Int) {
        done += "end $id"
        tasks = tasks.filter { it.id != id }
    }

    override suspend fun setPriority(id: Int, priority: TaskPriority) {
        if (isRefusing) throw CoreException(Failure("io", "refused"))
        done += "priority $id $priority"
    }

    override suspend fun openWindowsManager() {
        if (isRefusing) throw CoreException(Failure("io", "refused"))
        done += "windows"
    }
}
