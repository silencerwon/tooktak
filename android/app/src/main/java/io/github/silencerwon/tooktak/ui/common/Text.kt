package io.github.silencerwon.tooktak.ui.common

import java.time.LocalDate
import java.time.LocalTime
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import uniffi.tooktak_mobile.TaskStatus

/** A due date as the form holds it: a date, and a time when one was chosen. */
data class DueValue(val date: LocalDate, val time: LocalTime? = null) {
    /** `YYYY-MM-DD` or `YYYY-MM-DD HH:MM`: what the store accepts. */
    fun toInput(): String =
        if (time == null) date.toString() else "$date ${time.format(HOUR_MINUTE)}"

    /** How the due date is shown. The year is left out when it is this year. */
    fun label(today: LocalDate = LocalDate.now()): String {
        val pattern = if (date.year == today.year) "M월 d일 (E)" else "yyyy년 M월 d일 (E)"
        val day = date.format(DateTimeFormatter.ofPattern(pattern, Locale.KOREAN))
        return if (time == null) day else "$day ${time.format(HOUR_MINUTE)}"
    }

    companion object {
        private val HOUR_MINUTE: DateTimeFormatter = DateTimeFormatter.ofPattern("HH:mm")

        /**
         * Reads a due date: the notation of task files (`YYYY-MM-DD` or a date-time with an
         * offset) or of the form (`YYYY-MM-DD HH:MM`). A time is shown in the phone's zone.
         */
        fun parse(raw: String?, zone: ZoneId = ZoneId.systemDefault()): DueValue? {
            val text = raw?.trim().orEmpty()
            if (text.isEmpty()) return null
            return runCatching { DueValue(LocalDate.parse(text)) }
                .recoverCatching {
                    val at = OffsetDateTime.parse(text).atZoneSameInstant(zone)
                    DueValue(at.toLocalDate(), at.toLocalTime().withSecond(0).withNano(0))
                }
                .recoverCatching {
                    val (date, time) = text.split(' ', 'T', limit = 2)
                    DueValue(LocalDate.parse(date), LocalTime.parse(time))
                }
                .getOrNull()
        }
    }
}

fun TaskStatus.label(): String =
    when (this) {
        TaskStatus.INBOX -> "미분류"
        TaskStatus.TODO -> "할 일"
        TaskStatus.DOING -> "진행 중"
        TaskStatus.DONE -> "완료"
        TaskStatus.CANCELLED -> "취소"
    }

fun TaskStatus.isFinished(): Boolean = this == TaskStatus.DONE || this == TaskStatus.CANCELLED

/** A moment written with an offset, shown in the phone's zone. */
fun momentLabel(raw: String?, zone: ZoneId = ZoneId.systemDefault()): String? {
    val at = runCatching { OffsetDateTime.parse(raw).atZoneSameInstant(zone) }.getOrNull() ?: return null
    return at.format(DateTimeFormatter.ofPattern("M월 d일 HH:mm", Locale.KOREAN))
}
