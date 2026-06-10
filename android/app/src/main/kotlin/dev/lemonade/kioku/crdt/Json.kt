package dev.lemonade.kioku.crdt

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.put

/**
 * Hand-rolled JSON mapping that mirrors serde's output for the Rust
 * types exactly:
 *   Op     -> {"id":{"lamport":1,"replica":2},"seq":1,"note":"...","kind":{...}}
 *   OpKind -> internally tagged: {"type":"insert","parent":null,"ch":"a"}
 *   vv     -> integer keys become JSON object string keys: {"1":5}
 */
object OpJson {
    private val json = Json { ignoreUnknownKeys = true }

    fun opIdToJson(id: OpId): JsonObject = buildJsonObject {
        put("lamport", id.lamport)
        put("replica", id.replica)
    }

    fun opIdFromJson(e: JsonElement): OpId {
        val o = e.jsonObject
        return OpId(o["lamport"]!!.jsonPrimitive.long, o["replica"]!!.jsonPrimitive.long)
    }

    fun kindToJson(k: OpKind): JsonObject = buildJsonObject {
        when (k) {
            is OpKind.CreateNote -> put("type", "create_note")
            is OpKind.DeleteNote -> put("type", "delete_note")
            is OpKind.SetTitle -> {
                put("type", "set_title")
                put("title", k.title)
            }
            is OpKind.Insert -> {
                put("type", "insert")
                put("parent", k.parent?.let { opIdToJson(it) } ?: JsonNull)
                put("ch", k.ch)
            }
            is OpKind.Remove -> {
                put("type", "remove")
                put("target", opIdToJson(k.target))
            }
        }
    }

    fun kindFromJson(e: JsonElement): OpKind {
        val o = e.jsonObject
        return when (val type = o["type"]!!.jsonPrimitive.content) {
            "create_note" -> OpKind.CreateNote
            "delete_note" -> OpKind.DeleteNote
            "set_title" -> OpKind.SetTitle(o["title"]!!.jsonPrimitive.content)
            "insert" -> OpKind.Insert(
                parent = o["parent"].let { if (it == null || it == JsonNull) null else opIdFromJson(it) },
                ch = o["ch"]!!.jsonPrimitive.content,
            )
            "remove" -> OpKind.Remove(opIdFromJson(o["target"]!!))
            else -> error("unknown op kind: $type")
        }
    }

    fun opToJson(op: Op): JsonObject = buildJsonObject {
        put("id", opIdToJson(op.id))
        put("seq", op.seq)
        put("note", op.note)
        put("kind", kindToJson(op.kind))
    }

    fun opFromJson(e: JsonElement): Op {
        val o = e.jsonObject
        return Op(
            id = opIdFromJson(o["id"]!!),
            seq = o["seq"]!!.jsonPrimitive.long,
            note = o["note"]!!.jsonPrimitive.content,
            kind = kindFromJson(o["kind"]!!),
        )
    }

    fun opsToJson(ops: List<Op>): JsonArray = buildJsonArray {
        ops.forEach { add(opToJson(it)) }
    }

    fun opsFromJson(e: JsonElement): List<Op> = (e as JsonArray).map { opFromJson(it) }

    fun vvToJson(vv: Map<Long, Long>): JsonObject = buildJsonObject {
        vv.forEach { (replica, seq) -> put(replica.toString(), seq) }
    }

    fun vvFromJson(e: JsonElement): Map<Long, Long> =
        e.jsonObject.entries.associate { it.key.toLong() to it.value.jsonPrimitive.long }

    fun parse(text: String): JsonElement = json.parseToJsonElement(text)

    fun syncRequest(vv: Map<Long, Long>, ops: List<Op>): String = buildJsonObject {
        put("vv", vvToJson(vv))
        put("ops", opsToJson(ops))
    }.toString()
}
