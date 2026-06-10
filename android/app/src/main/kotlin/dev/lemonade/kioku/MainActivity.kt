package dev.lemonade.kioku

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.lemonade.kioku.crdt.NoteSummary
import kotlinx.coroutines.delay

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            MaterialTheme {
                KiokuApp()
            }
        }
    }
}

@Composable
fun KiokuApp(viewModel: KiokuViewModel = viewModel()) {
    val notes by viewModel.notes.collectAsState()
    val syncStatus by viewModel.syncStatus.collectAsState()
    var openNoteId by remember { mutableStateOf<String?>(null) }
    var showSettings by remember { mutableStateOf(false) }

    // Sync on launch and periodically while the app is open.
    LaunchedEffect(Unit) {
        while (true) {
            viewModel.sync()
            delay(15_000)
        }
    }

    val current = openNoteId
    if (current == null) {
        NoteListScreen(
            notes = notes,
            syncStatus = syncStatus,
            onOpen = { openNoteId = it },
            onCreate = { openNoteId = viewModel.createNote("") },
            onSync = viewModel::sync,
            onSettings = { showSettings = true },
        )
    } else {
        EditorScreen(
            viewModel = viewModel,
            noteId = current,
            note = notes.find { it.id == current },
            onBack = { openNoteId = null },
        )
    }

    if (showSettings) {
        SettingsDialog(viewModel = viewModel, onDismiss = { showSettings = false })
    }
}

@Composable
private fun NoteListScreen(
    notes: List<NoteSummary>,
    syncStatus: String,
    onOpen: (String) -> Unit,
    onCreate: () -> Unit,
    onSync: () -> Unit,
    onSettings: () -> Unit,
) {
    Scaffold(
        modifier = Modifier.safeDrawingPadding(),
        floatingActionButton = {
            ExtendedFloatingActionButton(onClick = onCreate) { Text("＋ 新規メモ") }
        },
    ) { padding ->
        Column(Modifier.padding(padding).padding(horizontal = 16.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("kioku 記", fontSize = 26.sp, fontWeight = FontWeight.Bold)
                Spacer(Modifier.weight(1f))
                TextButton(onClick = onSettings) { Text("設定") }
                Button(onClick = onSync) { Text("同期") }
            }
            Text(syncStatus, fontSize = 12.sp, color = MaterialTheme.colorScheme.outline)
            Spacer(Modifier.height(8.dp))
            LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(notes, key = { it.id }) { note ->
                    Card(onClick = { onOpen(note.id) }) {
                        Column(Modifier.fillMaxWidth().padding(12.dp)) {
                            Text(
                                note.title.ifEmpty { "(無題)" },
                                fontWeight = FontWeight.SemiBold,
                                fontSize = 16.sp,
                            )
                            val preview = note.text.lineSequence().firstOrNull() ?: ""
                            if (preview.isNotEmpty()) {
                                Text(
                                    preview,
                                    fontSize = 13.sp,
                                    color = MaterialTheme.colorScheme.outline,
                                    maxLines = 1,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun EditorScreen(
    viewModel: KiokuViewModel,
    noteId: String,
    note: NoteSummary?,
    onBack: () -> Unit,
) {
    var title by remember(noteId) { mutableStateOf(note?.title ?: "") }
    var body by remember(noteId) { mutableStateOf(note?.text ?: "") }

    fun flush() {
        viewModel.setTitle(noteId, title)
        viewModel.setText(noteId, body)
    }

    BackHandler {
        flush()
        onBack()
    }

    // Push edits into the CRDT shortly after typing pauses.
    LaunchedEffect(title, body) {
        delay(800)
        flush()
    }

    Scaffold(modifier = Modifier.safeDrawingPadding()) { padding ->
        Column(Modifier.padding(padding).padding(16.dp).fillMaxSize()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = { flush(); onBack() }) { Text("← 戻る") }
                Spacer(Modifier.weight(1f))
                TextButton(onClick = {
                    viewModel.deleteNote(noteId)
                    onBack()
                }) { Text("削除", color = MaterialTheme.colorScheme.error) }
            }
            OutlinedTextField(
                value = title,
                onValueChange = { title = it },
                label = { Text("タイトル") },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
            )
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = body,
                onValueChange = { body = it },
                label = { Text("本文") },
                modifier = Modifier.fillMaxWidth().weight(1f),
            )
        }
    }
}

@Composable
private fun SettingsDialog(viewModel: KiokuViewModel, onDismiss: () -> Unit) {
    val serverUrl by viewModel.serverUrl.collectAsState()
    var url by remember { mutableStateOf(serverUrl) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("同期サーバ") },
        text = {
            OutlinedTextField(
                value = url,
                onValueChange = { url = it },
                label = { Text("サーバURL") },
                singleLine = true,
            )
        },
        confirmButton = {
            TextButton(onClick = {
                viewModel.setServerUrl(url)
                onDismiss()
            }) { Text("保存") }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("キャンセル") }
        },
    )
}
