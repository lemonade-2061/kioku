package dev.lemonade.kioku

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.lemonade.kioku.crdt.KStore
import dev.lemonade.kioku.crdt.NoteSummary
import dev.lemonade.kioku.data.Repository
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

class KiokuViewModel(application: Application) : AndroidViewModel(application) {

    private val repo = Repository(application)
    private val store: KStore = repo.loadStore()

    private val _notes = MutableStateFlow(store.summaries())
    val notes: StateFlow<List<NoteSummary>> = _notes.asStateFlow()

    private val _syncStatus = MutableStateFlow("")
    val syncStatus: StateFlow<String> = _syncStatus.asStateFlow()

    private val _serverUrl = MutableStateFlow(repo.serverUrl)
    val serverUrl: StateFlow<String> = _serverUrl.asStateFlow()

    private fun refresh() {
        _notes.value = store.summaries()
    }

    private fun mutate(block: KStore.() -> Unit) {
        store.block()
        repo.persist(store)
        refresh()
    }

    fun createNote(title: String): String {
        var id = ""
        mutate { id = createNote(title) }
        return id
    }

    fun setText(note: String, text: String) {
        if (store.contains(note) && store.text(note) != text) {
            mutate { setText(note, text) }
        }
    }

    fun setTitle(note: String, title: String) {
        if (store.contains(note)) {
            mutate { setTitle(note, title) }
        }
    }

    fun deleteNote(note: String) {
        if (store.contains(note)) {
            mutate { deleteNote(note) }
        }
    }

    fun setServerUrl(url: String) {
        repo.serverUrl = url.trimEnd('/')
        _serverUrl.value = repo.serverUrl
    }

    fun sync() {
        viewModelScope.launch {
            _syncStatus.value = "同期中…"
            try {
                val pulled = repo.sync(store)
                refresh()
                _syncStatus.value = "同期完了（${pulled}件受信）"
            } catch (e: Exception) {
                _syncStatus.value = "同期失敗: ${e.message}"
            }
        }
    }
}
