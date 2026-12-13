package io.github.silencerwon.tooktak.ui.theme

/**
 * The colours of the app (design.md "색"): greys and one point colour. Plain numbers
 * (0xRRGGBB), so a test can measure them without a screen.
 */
data class Palette(
    /** The point colour: the logo, the + button, a ticked circle, the line under a tab. */
    val point: Long,
    /** The point colour for small text: "오늘", buttons made of text. */
    val pointText: Long,
    /** A mark drawn on the point colour. */
    val onPoint: Long,
    /** A faint wash of the point colour, behind something chosen. */
    val pointWash: Long,
    val onPointWash: Long,
    /** The screen. */
    val ground: Long,
    /** Sheets, dialogs, menus. */
    val plane: Long,
    /** A step away from the plane: a chip, a track. */
    val dent: Long,
    val text: Long,
    val faint: Long,
    /** The line between rows. */
    val line: Long,
    /** The rim of an empty circle and of a field. */
    val rim: Long,
    /** Overdue, failed, removing. */
    val late: Long,
    val onLate: Long,
    val lateWash: Long,
    val onLateWash: Long,
) {
    companion object {
        val Light = Palette(
            point = 0xD85A30,
            pointText = 0xB2451F,
            onPoint = 0xFFFFFF,
            pointWash = 0xFAECE7,
            onPointWash = 0x712B13,
            ground = 0xFAFAF8,
            plane = 0xFFFFFF,
            dent = 0xF1EFE8,
            text = 0x1F1F1D,
            faint = 0x6B6A65,
            line = 0xE7E5DE,
            rim = 0xB4B2A9,
            late = 0xA32D2D,
            onLate = 0xFFFFFF,
            lateWash = 0xFCEBEB,
            onLateWash = 0x791F1F,
        )

        val Dark = Palette(
            point = 0xF0997B,
            pointText = 0xF0997B,
            onPoint = 0x4A1B0C,
            pointWash = 0x4A1B0C,
            onPointWash = 0xF5C4B3,
            ground = 0x141413,
            plane = 0x1F1F1D,
            dent = 0x2C2C2A,
            text = 0xEDEBE4,
            faint = 0xA3A199,
            line = 0x2C2C2A,
            rim = 0x5F5E5A,
            late = 0xF09595,
            onLate = 0x501313,
            lateWash = 0x501313,
            onLateWash = 0xF7C1C1,
        )
    }
}
