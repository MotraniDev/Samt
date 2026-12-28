package com.motranisoft.samt.feature.backup

import androidx.annotation.StringRes
import com.motranisoft.samt.R
import com.motranisoft.samt.core.Core
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** The bridge refuses a longer backup; nothing longer is even read. */
const val MAX_BACKUP_BYTES = 16 * 1024 * 1024

/** What a restore would do, by the name of the file in the app. */
data class RestorePlan(
    val createdAtMs: Long,
    val replace: List<String>,
    val erase: List<String>,
    val keep: List<String>,
)

/** [skipped]: files that could not be read, so are not in [text]. */
data class Export(val text: String, val skipped: List<String>)

data class Previous(val savedAtMs: Long, val text: String)

private fun JSONArray.strings() = List(length()) { getString(it) }

private fun plan(json: JSONObject) = RestorePlan(
    createdAtMs = json.getLong("createdAtMs"),
    replace = json.getJSONArray("replace").strings(),
    erase = json.getJSONArray("erase").strings(),
    keep = json.getJSONArray("keep").strings(),
)

suspend fun Core.exportBackup(): Export = obj("backup.export").let {
    Export(it.getString("text"), it.getJSONArray("skipped").strings())
}

/** Checks a backup in full and changes nothing. */
suspend fun Core.inspectBackup(text: String): RestorePlan =
    plan(obj("backup.inspect", JSONObject().put("text", text)))

suspend fun Core.restoreBackup(text: String): RestorePlan =
    plan(obj("backup.restore", JSONObject().put("text", text)))

/** The data from before the last restore, or null when there was none. */
suspend fun Core.previousBackup(): Previous? = withContext(Dispatchers.IO) {
    (request("backup.previous") as? JSONObject)
        ?.let { Previous(it.getLong("savedAtMs"), it.getString("text")) }
}

/** The text of a picked file, or the code of why it is not one. */
sealed interface Picked {
    data class Text(val text: String) : Picked
    data class Refused(val code: String) : Picked
}

/** Reads at most [limit] bytes: the file picked may be anything, of any size. */
fun readBackup(input: InputStream, limit: Int = MAX_BACKUP_BYTES): Picked {
    val bytes = ByteArrayOutputStream()
    val buffer = ByteArray(64 * 1024)
    while (true) {
        val read = input.read(buffer)
        if (read < 0) break
        if (bytes.size() + read > limit) return Picked.Refused("backup_too_large")
        bytes.write(buffer, 0, read)
    }
    return try {
        // A strict decoder: a changed byte is damage, not a replacement character.
        Picked.Text(Charsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes.toByteArray())).toString())
    } catch (e: CharacterCodingException) {
        Picked.Refused("backup_damaged")
    }
}

/** The name of the data in a file, as the user knows it. */
@StringRes
fun dataName(file: String): Int = when (file) {
    "settings.json" -> R.string.backup_data_settings
    "challenge.json" -> R.string.backup_data_path
    "challenge-local.json" -> R.string.backup_data_counter
    else -> R.string.backup_data_adhkar
}

/** Why, in words. A damaged part is named apart, by [damagedPart]. */
@StringRes
fun problemText(code: String): Int = when {
    code == "backup_not_samt" -> R.string.backup_error_not_samt
    code == "backup_newer" -> R.string.backup_error_newer
    code == "backup_too_large" -> R.string.backup_error_too_large
    code.startsWith("backup_damaged") -> R.string.backup_error_damaged
    code == "backup_failed" -> R.string.backup_error_failed
    else -> R.string.backup_error_file
}

fun damagedPart(code: String): String? =
    code.substringAfter("backup_damaged:", "").ifEmpty { null }

private val moment = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm", Locale.ROOT)
private val day = DateTimeFormatter.ofPattern("yyyy-MM-dd", Locale.ROOT)

/** Date and time with 0-9. */
fun momentText(epochMs: Long, zone: ZoneId = ZoneId.systemDefault()): String =
    moment.format(Instant.ofEpochMilli(epochMs).atZone(zone))

fun backupFileName(epochMs: Long, zone: ZoneId = ZoneId.systemDefault()): String =
    "samt-backup-${day.format(Instant.ofEpochMilli(epochMs).atZone(zone))}.json"
