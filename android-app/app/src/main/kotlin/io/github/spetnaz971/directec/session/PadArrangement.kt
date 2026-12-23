// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import io.github.spetnaz971.directec.data.Place
import kotlin.math.hypot

fun arrange(controls: List<Control>, places: Map<String, Place>, width: Float, height: Float): List<Control> {
    val together = place(controls.groupBy { it.id }, places, width, height)
    val ids = controls.map { it.id }.toSet()
    return place(together.groupBy { it.name }, places - ids, width, height)
}

private fun place(groups: Map<String, List<Control>>, places: Map<String, Place>, width: Float, height: Float): List<Control> =
    groups.flatMap { (id, group) ->
        val place = places[id] ?: return@flatMap group
        val box = boxOf(group)
        val x = within(box.x + place.dx * width, box.width * place.scale, width)
        val y = within(box.y + place.dy * height, box.height * place.scale, height)
        group.map {
            it.copy(
                x = x + (it.x - box.x) * place.scale,
                y = y + (it.y - box.y) * place.scale,
                radius = it.radius * place.scale,
            )
        }
    }

private class Box(val x: Float, val y: Float, val width: Float, val height: Float)

private fun boxOf(group: List<Control>): Box {
    val left = group.minOf { it.x - it.radius }
    val right = group.maxOf { it.x + it.radius }
    val top = group.minOf { it.y - it.radius }
    val bottom = group.maxOf { it.y + it.radius }
    return Box((left + right) / 2, (top + bottom) / 2, right - left, bottom - top)
}

private fun within(middle: Float, size: Float, screen: Float): Float =
    if (size >= screen) screen / 2 else middle.coerceIn(size / 2, screen - size / 2)

class PadArrangement(
    private val usual: List<Control>,
    private val width: Float,
    private val height: Float,
    places: Map<String, Place>,
    first: String? = null,
) {
    var isSplit = usual.any { it.name != it.id && (it.name in places || it.name == first) }
        private set

    var places = places
        private set
    var controls = arrange(usual, places, width, height)
        private set

    var chosen: String? = first
        private set
    private var isHeld = false

    val hasParts: Boolean get() = usual.any { it.name != it.id && (it.id == chosen || it.name == chosen) }

    fun isChosen(control: Control): Boolean = chosen != null && (chosen == control.id || chosen == control.name)

    fun grab(x: Float, y: Float) {
        val nearest = controls.minByOrNull { hypot(x - it.x, y - it.y) - it.radius } ?: return
        isHeld = hypot(x - nearest.x, y - nearest.y) <= nearest.radius * REACH
        if (isHeld) chosen = if (isSplit) nearest.name else nearest.id
    }

    fun drag(dx: Float, dy: Float) {
        val id = chosen?.takeIf { isHeld } ?: return
        change(id) { it.copy(dx = it.dx + dx / width, dy = it.dy + dy / height) }
    }

    fun drop() {
        isHeld = false
        val id = chosen ?: return
        val now = boxOf(controls.filter(::isChosen))
        val before = boxOf(arrange(usual, places - id, width, height).filter(::isChosen))
        change(id) { it.copy(dx = (now.x - before.x) / width, dy = (now.y - before.y) / height) }
    }

    fun resize(factor: Float) {
        val id = chosen ?: return
        change(id) { it.copy(scale = (it.scale * factor).coerceIn(SMALLEST, LARGEST)) }
    }

    fun split() {
        val group = usual.first { it.name != it.id && isChosen(it) }.id
        isSplit = !isSplit
        chosen = if (isSplit) null else group
        if (!isSplit) places = places - usual.filter { it.id == group }.map { it.name }.toSet()
        controls = arrange(usual, places, width, height)
    }

    fun reset() {
        chosen = null
        isSplit = false
        places = emptyMap()
        controls = usual
    }

    private fun change(id: String, transform: (Place) -> Place) {
        places = places + (id to transform(places[id] ?: Place()))
        controls = arrange(usual, places, width, height)
    }

    private companion object {
        const val REACH = 1.4f
        const val SMALLEST = 0.6f
        const val LARGEST = 1.8f
    }
}
