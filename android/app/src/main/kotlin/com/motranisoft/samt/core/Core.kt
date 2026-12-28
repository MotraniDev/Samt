package com.motranisoft.samt.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** An op answered `ok: false`. [code] is its `error`, such as `invalid_field:latitude`. */
class CoreException(val code: String) : Exception(code) {
    /** The field a refused form names, or null. */
    val invalidField: String?
        get() = code.substringAfter("invalid_field:", "").ifEmpty { null }
}

/**
 * The typed door to Rust. Every request carries [settingsPath] as `path`.
 * A feature adds its calls as extension functions in its own package.
 */
class Core(val settingsPath: String, private val bridge: CoreBridge = NativeCore) {
    suspend fun obj(op: String, args: JSONObject = JSONObject()): JSONObject =
        withContext(Dispatchers.IO) { request(op, args) as JSONObject }

    suspend fun array(op: String, args: JSONObject = JSONObject()): JSONArray =
        withContext(Dispatchers.IO) { request(op, args) as JSONArray }

    /** Blocking: for receivers and services that are already off the main thread. */
    fun request(op: String, args: JSONObject = JSONObject()): Any {
        args.put("path", settingsPath)
        val answer = JSONObject(bridge.call(JSONObject().put("op", op).put("args", args).toString()))
        if (!answer.getBoolean("ok")) {
            val error = answer.getString("error")
            AppLog.line("$op refused: ${safeCode(error)}")
            throw CoreException(error)
        }
        return answer.get("data")
    }
}

fun <T> JSONArray.mapObjects(transform: (JSONObject) -> T): List<T> =
    List(length()) { transform(getJSONObject(it)) }

/** Null for a missing key and for JSON `null`, which `optString` would give as "null". */
fun JSONObject.stringOrNull(key: String): String? = if (isNull(key)) null else getString(key)
