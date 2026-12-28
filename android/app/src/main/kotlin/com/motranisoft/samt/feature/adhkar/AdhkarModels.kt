package com.motranisoft.samt.feature.adhkar

import com.motranisoft.samt.core.Core
import com.motranisoft.samt.core.mapObjects
import com.motranisoft.samt.core.stringOrNull
import org.json.JSONObject

/** A collection in the library; [done] is how many of its [items] were read today. */
data class CollectionSummary(val slug: String, val items: Int, val done: Int)

data class AdhkarGroup(val key: String, val collections: List<CollectionSummary>)

/** One remembrance. The Arabic texts are `samt-core`'s, unchanged. */
data class Dhikr(
    val id: String,
    val body: String,
    val istiadhah: String?,
    val basmala: String?,
    val quranic: Boolean,
    val benefit: String?,
    val reference: String?,
    val target: Int,
    val count: Int,
) {
    val done get() = count >= target
}

data class Reader(
    val slug: String,
    val items: List<Dhikr>,
    val index: Int,
    val autoAdvance: Boolean,
    val textStep: Int,
) {
    val current get() = items[index]
    val doneItems get() = items.count { it.done }
    val complete get() = doneItems == items.size

    fun withCount(id: String, count: Int) =
        copy(items = items.map { if (it.id == id) it.copy(count = count) else it })
}

/** Where a tap left the reading. */
data class Counted(val count: Int, val advanceTo: Int?, val completedNow: Boolean)

suspend fun Core.adhkarLibrary(): List<AdhkarGroup> =
    obj("library.adhkar").getJSONArray("groups").mapObjects { group ->
        AdhkarGroup(
            key = group.getString("key"),
            collections = group.getJSONArray("collections").mapObjects {
                CollectionSummary(it.getString("slug"), it.getInt("items"), it.getInt("done"))
            },
        )
    }

suspend fun Core.adhkarReader(slug: String): Reader {
    val json = obj("library.reader", JSONObject().put("slug", slug))
    val items = json.getJSONArray("items").mapObjects {
        Dhikr(
            id = it.getString("id"),
            body = it.getString("body"),
            istiadhah = it.stringOrNull("istiadhah"),
            basmala = it.stringOrNull("basmala"),
            quranic = it.getBoolean("quranic"),
            benefit = it.stringOrNull("benefit"),
            reference = it.stringOrNull("reference"),
            target = it.getInt("target"),
            count = it.getInt("count"),
        )
    }
    return Reader(
        slug = json.getString("slug"),
        items = items,
        index = json.getInt("index"),
        autoAdvance = json.getBoolean("autoAdvance"),
        textStep = json.getInt("textStep"),
    )
}

private suspend fun Core.counted(op: String, slug: String, itemId: String): Counted {
    val json = obj(op, JSONObject().put("slug", slug).put("itemId", itemId))
    return Counted(
        count = json.getInt("count"),
        advanceTo = if (json.isNull("advanceTo")) null else json.getInt("advanceTo"),
        completedNow = json.getBoolean("completedNow"),
    )
}

suspend fun Core.countDhikr(slug: String, itemId: String) = counted("library.count", slug, itemId)

suspend fun Core.finishDhikr(slug: String, itemId: String) = counted("library.finishItem", slug, itemId)

suspend fun Core.seekDhikr(slug: String, index: Int) {
    obj("library.seek", JSONObject().put("slug", slug).put("index", index))
}

suspend fun Core.resetAdhkar(slug: String) {
    obj("library.reset", JSONObject().put("slug", slug))
}

suspend fun Core.setAdhkarTextStep(step: Int): Int =
    obj("library.setTextStep", JSONObject().put("step", step)).getInt("textStep")

suspend fun Core.setAdhkarAutoAdvance(enabled: Boolean) {
    obj("library.setAutoAdvance", JSONObject().put("enabled", enabled))
}
