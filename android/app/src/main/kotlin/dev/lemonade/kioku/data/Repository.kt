package dev.lemonade.kioku.data

import android.content.Context
import dev.lemonade.kioku.crdt.KStore
import dev.lemonade.kioku.crdt.Op
import dev.lemonade.kioku.crdt.OpJson
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import kotlin.random.Random

class Repository(context: Context) {

    private val prefs = context.getSharedPreferences("kioku", Context.MODE_PRIVATE)
    private val oplogFile = File(context.filesDir, "oplog.jsonl")

    val replica: Long = run {
        val existing = prefs.getLong("replica", 0L)
        if (existing != 0L) existing
        else Random.nextLong(1L, 0xFFFFFFFFL).also { prefs.edit().putLong("replica", it).apply() }
    }

    var serverUrl: String
        get() = prefs.getString("server_url", "http://127.0.0.1:8765")!!
        set(value) {
            prefs.edit().putString("server_url", value).apply()
        }

    private var serverVv: Map<Long, Long>
        get() = prefs.getString("server_vv", null)
            ?.let { OpJson.vvFromJson(OpJson.parse(it)) }
            ?: emptyMap()
        set(value) {
            prefs.edit().putString("server_vv", OpJson.vvToJson(value).toString()).apply()
        }

    fun loadStore(): KStore {
        val ops: List<Op> = if (oplogFile.exists()) {
            oplogFile.readLines()
                .filter { it.isNotBlank() }
                .map { OpJson.opFromJson(OpJson.parse(it)) }
        } else {
            emptyList()
        }
        return KStore.load(replica, ops)
    }

    fun persist(store: KStore) {
        val tmp = File(oplogFile.parentFile, "oplog.jsonl.tmp")
        tmp.bufferedWriter().use { w ->
            for (op in store.allOps()) {
                w.write(OpJson.opToJson(op).toString())
                w.newLine()
            }
        }
        tmp.renameTo(oplogFile)
    }

    /** One sync round; returns ops pulled. Throws on network errors. */
    suspend fun sync(store: KStore): Int = withContext(Dispatchers.IO) {
        val body = OpJson.syncRequest(store.versionVector(), store.opsSince(serverVv))
        val conn = URL("$serverUrl/api/sync").openConnection() as HttpURLConnection
        try {
            conn.requestMethod = "POST"
            conn.connectTimeout = 5000
            conn.readTimeout = 10000
            conn.doOutput = true
            conn.setRequestProperty("Content-Type", "application/json")
            conn.outputStream.use { it.write(body.toByteArray()) }
            if (conn.responseCode != 200) {
                error("HTTP ${conn.responseCode}")
            }
            val respText = conn.inputStream.bufferedReader().readText()
            val resp = OpJson.parse(respText).jsonObject
            val pulled = store.receive(OpJson.opsFromJson(resp["ops"]!!.jsonArray))
            serverVv = OpJson.vvFromJson(resp["vv"]!!)
            persist(store)
            pulled
        } finally {
            conn.disconnect()
        }
    }
}
