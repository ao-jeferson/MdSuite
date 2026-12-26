package io.github.ao_jeferson.mdsuite

import android.app.Application
import android.content.Intent
import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** One row on screen. Lists and quotes are flat, so a long one stays fast. */
data class Row(
    val block: Block,
    val depth: Int = 0,
    val marker: String? = null,
    /** The alert, or an empty text, of each quote around the row. */
    val quotes: List<String> = emptyList(),
    /** The title of an alert. */
    val alert: String? = null,
)

class OpenDocument(
    val uri: Uri,
    val name: String,
    /** Where the file is in the open folder, if it came from there. */
    val path: String?,
    val modified: Long?,
    val rows: List<Row>,
) {
    val outline = rows.withIndex().mapNotNull { (index, row) ->
        (row.block as? Block.Heading)?.let { index to it }
    }

    fun row(section: String) = outline.find { it.second.id.equals(section, true) }?.first
}

class ReaderModel(private val app: Application) : AndroidViewModel(app) {
    var document by mutableStateOf<OpenDocument?>(null)
        private set
    var library by mutableStateOf<Library?>(null)
        private set
    var isScanning by mutableStateOf(false)
        private set
    var message by mutableStateOf<String?>(null)

    /** The row to go to, with a number so that the same one can be asked twice. */
    var target by mutableStateOf<Pair<Int, Int>?>(null)
        private set

    private val files get() = app.contentResolver
    private var opening: Job? = null
    private var scanning: Job? = null
    private var targets = 0

    fun open(uri: Uri, path: String? = null, section: String? = null) {
        opening?.cancel()
        opening = viewModelScope.launch {
            val opened = load(uri, path)
            opened.onSuccess {
                document = it
                message = null
                if (section != null) goTo(section) else goTo(0)
            }
            opened.onFailure { message = it.message }
        }
    }

    fun openFolder(tree: Uri) {
        scanning?.cancel()
        scanning = viewModelScope.launch {
            isScanning = true
            library = null
            val found = withContext(Dispatchers.IO) { files.scan(tree) }
            library = found
            isScanning = false
            found.first?.let { open(it.uri, it.path) }
        }
    }

    /** Pick up edits made in another app, keeping the reading position. */
    suspend fun reloadIfChanged() {
        val open = document ?: return
        val modified = withContext(Dispatchers.IO) { files.modifiedTime(open.uri) }
        if (modified == null || modified == open.modified) return
        load(open.uri, open.path).onSuccess { if (document === open) document = it }
    }

    fun goTo(row: Int) {
        target = row to ++targets
    }

    private fun goTo(section: String) {
        val row = document?.row(section)
        if (row == null) message = app.getString(R.string.missing_section, section) else goTo(row)
    }

    /** Follow a link. A document can only open web pages and other documents. */
    fun follow(link: String) {
        val lower = link.lowercase()
        if (listOf("http://", "https://", "mailto:").any(lower::startsWith)) {
            val action = if (lower.startsWith("mailto:")) Intent.ACTION_SENDTO else Intent.ACTION_VIEW
            val intent = Intent(action, Uri.parse(link)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            runCatching { app.startActivity(intent) }.onFailure { unsupported(link) }
            return
        }
        val section = link.substringAfter('#', "").let(Uri::decode)
        val file = Uri.decode(link.substringBefore('#'))
        if (file.isEmpty()) {
            goTo(section)
            return
        }
        val found = document?.path?.let { library?.resolve(it, file) }
        if (found != null && isMarkdown(found.name)) {
            open(found.uri, found.path, section.ifEmpty { null })
        } else {
            unsupported(link)
        }
    }

    /** A picture of the open folder. Remote ones are never fetched. */
    fun picture(url: String): Uri? {
        val from = document?.path ?: return null
        return library?.resolve(from, Uri.decode(url))?.uri
    }

    private fun unsupported(link: String) {
        message = app.getString(R.string.unsupported_link, link)
    }

    private suspend fun load(uri: Uri, path: String?) = withContext(Dispatchers.IO) {
        val name = files.displayName(uri)
        try {
            val modified = files.modifiedTime(uri)
            val bytes = files.readLimited(uri)
            if (bytes == null) {
                Result.failure(Exception(app.getString(R.string.too_large)))
            } else {
                val rows = buildList { addRows(Engine.document(bytes), Row(Block.Rule)) }
                Result.success(OpenDocument(uri, name, path, modified, rows))
            }
        } catch (_: Exception) {
            Result.failure(Exception(app.getString(R.string.open_failed, name)))
        }
    }
}

private fun MutableList<Row>.addRows(blocks: List<Block>, place: Row) {
    for (block in blocks) {
        when (block) {
            is Block.Quote -> {
                val inside = place.copy(quotes = place.quotes + block.alert.orEmpty())
                if (block.alert != null) {
                    add(inside.copy(block = Block.Paragraph(emptyList()), alert = block.alert))
                }
                addRows(block.blocks, inside)
            }
            is Block.ItemList -> block.items.forEachIndexed { index, item ->
                val marker = when {
                    item.checked == true -> "☑"
                    item.checked == false -> "☐"
                    block.start != null -> "${block.start + index}."
                    else -> "•"
                }
                addItem(marker, item.blocks, place)
            }
            is Block.Footnote -> addItem("${block.label}.", block.blocks, place)
            else -> add(place.copy(block = block))
        }
    }
}

/** The marker goes on the first row of the item. */
private fun MutableList<Row>.addItem(marker: String, blocks: List<Block>, place: Row) {
    val inside = place.copy(depth = place.depth + 1)
    val first = blocks.firstOrNull()
    if (first is Block.Paragraph) {
        add(inside.copy(block = first, marker = marker))
        addRows(blocks.drop(1), inside)
    } else {
        add(inside.copy(block = Block.Paragraph(emptyList()), marker = marker))
        addRows(blocks, inside)
    }
}
